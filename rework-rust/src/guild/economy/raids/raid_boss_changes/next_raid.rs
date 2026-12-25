//! Keeping the coming raid in step with its boss.
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use crate::raids::raid_spells;
use entities_games::{
    economy_config as config, rpg_raid as raid,
    rpg_raid_boss::{Column, Entity, Model},
};
use sea_query::{Func, Order};

const SCHEDULED: &str = "SCHEDULED";

/// The boss the raid to come should have: the one the server chose, else the
/// one already drawn, else another one drawn.
async fn boss_to_come(
    db: &ADb,
    chosen: &config::Model,
    drawn: Option<&str>,
) -> Result<Option<Model>, DbErr> {
    let playable = || {
        Entity::find()
            .filter(Column::GuildId.eq(chosen.guild_id.as_str()))
            .filter(Column::Enabled.eq(true))
    };
    let name = chosen.raid_boss_name.as_deref();
    if let Some(name) = name.filter(|name| !name.is_empty()) {
        let fixed = playable().filter(Column::Name.eq(name)).one(db).await?;
        if fixed.is_some() {
            return Ok(fixed);
        }
    }
    if let Some(drawn) = drawn {
        let drawn = playable().filter(Column::Id.eq(drawn)).one(db).await?;
        if drawn.is_some() {
            return Ok(drawn);
        }
    }
    playable()
        .order_by(Expr::expr(Func::random()), Order::Asc)
        .one(db)
        .await
}

/// Writes the boss again on the raid to come: it keeps a copy of it, drawn up
/// to a week ahead. What fails is told, nothing more: the change that calls
/// this is already written.
pub(crate) async fn follow_in_next_raid(db: &ADb, chosen: &config::Model) {
    if let Err(error) = try_follow(db, chosen).await {
        tracing::error!(%error, "boss du raid à venir non repris");
    }
}

async fn try_follow(db: &ADb, chosen: &config::Model) -> Result<(), DbErr> {
    let next = raid::Entity::find()
        .filter(raid::Column::GuildId.eq(chosen.guild_id.as_str()))
        .filter(raid::Column::Status.eq(SCHEDULED))
        .order_by_asc(raid::Column::OpensAt)
        .one(db)
        .await?;
    let Some(next) = next else {
        return Ok(());
    };
    let Some(boss) = boss_to_come(db, chosen, next.boss_id.as_deref()).await? else {
        return Ok(());
    };
    // Unless it opened in the meantime.
    raid::Entity::update_many()
        .set(raid::ActiveModel {
            boss_id: Set(Some(boss.id)),
            boss_name: Set(boss.name),
            boss_emoji: Set(boss.emoji),
            boss_level: Set(boss.level),
            boss_attack: Set(boss.attack),
            boss_defense: Set(boss.defense),
            boss_speed: Set(boss.speed),
            boss_spells: Set(Value::Array(raid_spells::of_boss(&boss.spells))),
            ..Default::default()
        })
        .filter(raid::Column::Id.eq(next.id))
        .filter(raid::Column::Status.eq(SCHEDULED))
        .exec(db)
        .await?;
    Ok(())
}

/// The server's choice of a boss goes by its name: it follows a new one, and
/// is forgotten with the boss.
pub(super) async fn follow_in_settings(
    db: &ADb,
    data_id: &str,
    name: &str,
    new_name: Option<&str>,
) -> Result<(), DbErr> {
    let new_name = new_name.map(str::to_string);
    config::Entity::update_many()
        .col_expr(config::Column::RaidBossName, Expr::value(new_name))
        .filter(config::Column::GuildId.eq(data_id))
        .filter(config::Column::RaidBossName.eq(name))
        .exec(db)
        .await?;
    Ok(())
}
