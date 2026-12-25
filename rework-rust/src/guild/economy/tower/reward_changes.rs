//! `POST /economy/tower/rewards` and `DELETE
//! /economy/tower/rewards/{reward_id}`: what the Tower sells for shards, and
//! what it gives at a floor.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::ActiveValue::Unchanged;

use super::MOST_REWARDS;
use crate::{
    enter,
    formulaires::TowerReward,
    record_write, refused,
    rewards::reward_checks::{check_items, check_role, check_titles},
};
use base_database::whole_row::whole_row;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_games::rpg_tower_reward::{ActiveModel, Column, Entity, Model};
use guild_core::{access::InGuild, network::data_server};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

#[derive(Deserialize)]
pub struct RewardInPath {
    reward_id: String,
}

async fn find(db: &ADb, data_id: &str, reward_id: &str) -> Result<Model, Failure> {
    let reward = Entity::find_by_id(reward_id)
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    reward.ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.tower_reward_not_found"))
}

/// `POST /economy/tower/rewards`: adds a reward, or writes the one whose `id`
/// is sent.
pub async fn save_reward(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let columns = TowerReward::read(&body)?;
    let data_id = data_server(db, &member.guild_id).await;
    let named = |name: &str| -> Vec<&str> {
        let named = Some(text(body.get(name))).filter(|named| !named.is_empty());
        named.into_iter().collect()
    };
    check_titles(db, &data_id, &named("titleId")).await?;
    for role_id in named("roleId") {
        check_role(db, &member, role_id).await?;
    }
    check_items(db, &member, &data_id, &named("itemName")).await?;

    let id = body.get("id").and_then(Value::as_str);
    let (reward, action) = if let Some(id) = id.filter(|id| !id.is_empty()) {
        find(db, &data_id, id).await?;
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        (row.update(db).await?, "Modification récompense de Tour")
    } else {
        let count = Entity::find()
            .filter(Column::GuildId.eq(data_id.as_str()))
            .count(db)
            .await?;
        if count >= u64::from(MOST_REWARDS) {
            let why = tf("api.tower_too_many_rewards", &[MOST_REWARDS]);
            return Err(Failure::refused(WRONG, &why));
        }
        let row = ActiveModel {
            guild_id: Set(data_id),
            ..columns
        };
        (row.insert(db).await?, "Création récompense de Tour")
    };
    record_write(&engine, &member, "Manuel", action, &reward.name).await;
    Ok(Json(json!({ "reward": whole_row(&reward) })).into_response())
}

/// `DELETE /economy/tower/rewards/{reward_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(RewardInPath { reward_id }): Path<RewardInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let reward = find(db, &data_id, &reward_id).await?;
    Entity::delete_by_id(reward_id).exec(db).await?;

    let action = "Suppression récompense de Tour";
    record_write(&engine, &member, "Manuel", action, &reward.name).await;
    Ok(Json(json!({ "success": true })).into_response())
}
