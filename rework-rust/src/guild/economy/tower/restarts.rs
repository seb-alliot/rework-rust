//! `POST /economy/tower/reset` and `POST /economy/tower/season`: the Tower
//! starting over, for good or for a new ranking.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::{ExprTrait, TransactionTrait};
use sea_query::{Func, extension::postgres::PgBinOper};

use crate::{
    common::{
        db::{create_or_change, now},
        request::JsonBody,
        response::Failure,
    },
    entities::{
        rpg_tower_config as tower, rpg_tower_profile as climber, rpg_tower_reward as reward,
        rpg_tower_run as run,
    },
    guild::{
        access::InGuild,
        economy::{enter, written},
        network::data_server,
    },
};

/// `POST /economy/tower/reset`: `{ everything }`. The climbs and what the
/// players earned in the tower go; with `everything`, its settings, its floors
/// and its rewards too. What was given to their character stays.
pub async fn reset(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let is_whole = body.get("everything") == Some(&Value::Bool(true));
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();

    let transaction = db.begin().await?;
    let runs = run::Entity::delete_many()
        .filter(run::Column::GuildId.eq(data_id))
        .exec(&transaction)
        .await?
        .rows_affected;
    let profiles = climber::Entity::delete_many()
        .filter(climber::Column::GuildId.eq(data_id))
        .exec(&transaction)
        .await?
        .rows_affected;
    let mut rewards = 0;
    if is_whole {
        rewards = reward::Entity::delete_many()
            .filter(reward::Column::GuildId.eq(data_id))
            .exec(&transaction)
            .await?
            .rows_affected;
        tower::Entity::delete_by_id(member.guild_id.clone())
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let (action, rest) = if is_whole {
        let rest = format!(", {rewards} récompense(s), réglages et étages");
        ("Réinitialisation complète de la Tour", rest)
    } else {
        ("Réinitialisation des joueurs de la Tour", String::new())
    };
    let details = format!("{profiles} profil(s), {runs} ascension(s){rest} effacés");
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({
        "success": true,
        "runs": runs,
        "profiles": profiles,
        "rewards": rewards,
    }))
    .into_response())
}

/// Takes the milestones back from the players, who may earn them again. What
/// they bought once stays bought.
async fn give_milestones_back(db: &impl ConnectionTrait, data_id: &str) -> Result<(), DbErr> {
    let milestones: Vec<String> = reward::Entity::find()
        .select_only()
        .column(reward::Column::Id)
        .filter(reward::Column::GuildId.eq(data_id))
        .filter(reward::Column::Kind.eq("MILESTONE"))
        .into_tuple()
        .all(db)
        .await?;
    if milestones.is_empty() {
        return Ok(());
    }
    let claimed = climber::Column::ClaimedRewardIds;
    let mut left = Expr::col(claimed);
    for id in &milestones {
        let without = Func::cust("array_remove").args([left, Expr::val(id.clone())]);
        left = Expr::expr(without);
    }
    climber::Entity::update_many()
        .col_expr(claimed, left)
        .filter(climber::Column::GuildId.eq(data_id))
        .filter(Expr::col(claimed).binary(PgBinOper::Overlap, Expr::value(milestones)))
        .exec(db)
        .await?;
    Ok(())
}

/// `POST /economy/tower/season`: `{ resetMilestones }`, on unless it is sent
/// off. The ranking starts from nothing; the shards, the upgrades and the best
/// climb of all times stay.
pub async fn new_season(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let with_milestones = body.get("resetMilestones") != Some(&Value::Bool(false));
    let data_id = data_server(db, &member.guild_id).await;

    let transaction = db.begin().await?;
    let row = tower::ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        season_started_at: Set(now()),
        ..Default::default()
    };
    create_or_change(&transaction, row, &[tower::Column::GuildId]).await?;
    let players = climber::Entity::update_many()
        .col_expr(climber::Column::BestFloor, Expr::value(0))
        .col_expr(climber::Column::BestRooms, Expr::value(0))
        .col_expr(
            climber::Column::BestFloorAt,
            Expr::value(None::<NaiveDateTime>),
        )
        .col_expr(climber::Column::UpdatedAt, Expr::value(now()))
        .filter(climber::Column::GuildId.eq(data_id.as_str()))
        .exec(&transaction)
        .await?
        .rows_affected;
    if with_milestones {
        give_milestones_back(&transaction, &data_id).await?;
    }
    transaction.commit().await?;

    let rest = if with_milestones {
        ", paliers regagnables"
    } else {
        ""
    };
    let details = format!("{players} profil(s) remis à zéro au classement{rest}");
    let action = "Nouvelle saison de la Tour";
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "success": true, "reset": players })).into_response())
}
