//! What the ranking of every server asks for at set times: taking the points of those who
//! are away, giving back the missed days a streak survives, and forgetting old movements.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition};
use sea_query::{ExprTrait, Func};

use super::inactivity_decay::pass::Pass;
use base_database::db::now;
use entities_progression::{
    ranked_config as settings,
    ranked_member::{ActiveModel, Column, Entity},
    ranked_rp_log as movement,
};
use guild_core::network::data_server_of;

/// The longest curve drawn from the movements.
const DAYS_KEPT: i64 = 90;

/// The settings that are `which`, on the servers with a ranking. A server that uses the
/// data of its network keeps an old line, which counts no more.
async fn settings_of_servers(db: &ADb, which: Condition) -> Result<Vec<settings::Model>, DbErr> {
    let found = settings::Entity::find()
        .filter(settings::Column::Enabled.eq(true))
        .filter(which)
        .all(db)
        .await?;
    let mut in_use = Vec::with_capacity(found.len());
    for settings in found {
        if data_server_of(db, &settings.guild_id, Entity).await == settings.guild_id {
            in_use.push(settings);
        }
    }
    Ok(in_use)
}

/// Today's pass on every server. The roles only follow on those that `is_served`.
pub async fn take_points_of_absent(db: &ADb, is_served: fn(&str) -> bool) -> Result<(), DbErr> {
    let which = Condition::all().add(settings::Column::DecayEnabled.eq(true));
    for server in settings_of_servers(db, which).await? {
        let guild_id = server.guild_id.as_str();
        match Pass::run(db, guild_id, guild_id).await {
            Ok(pass) if is_served(guild_id) => pass.lower_roles(db, guild_id).await,
            Ok(_) => {}
            Err(error) => {
                tracing::error!(%error, guild_id, "perte de points pour inactivité en échec");
            }
        }
    }
    Ok(())
}

/// Gives each member the missed days of the week, up to as many as the server lets them
/// keep.
pub async fn give_streak_freezes(db: &ADb) -> Result<(), DbErr> {
    let which = Condition::all()
        .add(settings::Column::StreakEnabled.eq(true))
        .add(settings::Column::StreakWeeklyFreezes.gt(0));
    for server in settings_of_servers(db, which).await? {
        let (guild_id, most) = (server.guild_id.as_str(), server.streak_max_freezes);
        let more = Expr::col(Column::StreakFreezes).add(server.streak_weekly_freezes);
        let given = Entity::update_many()
            .set(ActiveModel {
                updated_at: Set(now()),
                ..Default::default()
            })
            .col_expr(
                Column::StreakFreezes,
                Func::least([more, Expr::value(most)]).into(),
            )
            .filter(Column::GuildId.eq(guild_id))
            .filter(Column::StreakFreezes.ne(most))
            .exec(db)
            .await;
        if let Err(error) = given {
            tracing::error!(%error, guild_id, "gels de série non rechargés");
        }
    }
    Ok(())
}

pub async fn forget_old_movements(db: &ADb) -> Result<(), DbErr> {
    movement::Entity::delete_many()
        .filter(movement::Column::CreatedAt.lt(now() - TimeDelta::days(DAYS_KEPT)))
        .exec(db)
        .await?;
    Ok(())
}
