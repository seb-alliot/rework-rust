//! `POST /economy/tower/rewards` and `DELETE
//! /economy/tower/rewards/{reward_id}`: what the Tower sells for shards, and
//! what it gives at a floor.
use runique::prelude::serde_json::Value;
use runique::sea_orm::ActiveValue::Unchanged;
use runique::{prelude::*, translation::tf};

use super::MOST_REWARDS;
use crate::{
    answer_of, enter,
    formulaires::TowerReward,
    record_write, refused,
    rewards::reward_checks::{check_items, check_role, check_titles},
};
use base_database::whole_row::whole_row;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_games::rpg_tower_reward::{ActiveModel, Column, Entity};
use guild_core::{access::InGuild, network::data_server_of};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

#[derive(Deserialize)]
pub struct RewardInPath {
    reward_id: String,
}

/// The name of the reward.
async fn find(db: &ADb, data_id: &str, reward_id: &str) -> Result<String, Failure> {
    let reward = search!(Entity => Id eq reward_id, GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::Name)
        .into_tuple()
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
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let named = |name: &str| -> Vec<&str> {
        let named = Some(text(body.get(name))).filter(|named| !named.is_empty());
        named.into_iter().collect()
    };
    let (title_ids, role_ids, items) = (named("titleId"), named("roleId"), named("itemName"));
    let role = async {
        match role_ids.first() {
            Some(role_id) => check_role(db, &member, role_id).await,
            None => Ok(()),
        }
    };
    let id = body.get("id").and_then(Value::as_str);
    let id = id.filter(|id| !id.is_empty());
    // The reward to change is there, or the tower has room for another.
    let count = async {
        match id {
            Some(id) => find(db, &data_id, id).await.map(|_| 0),
            None => {
                let of_server = search!(Entity => GuildId eq data_id.as_str());
                Ok(of_server.count(db).await?)
            }
        }
    };
    let (titles, role, items, count) = tokio::join!(
        check_titles(db, &data_id, &title_ids),
        role,
        check_items(db, &member, &data_id, &items),
        count,
    );
    titles.and(role).and(items)?;
    let count = count?;
    let (reward, action) = if let Some(id) = id {
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        (row.update(db).await?, "Modification récompense de Tour")
    } else {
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
    Ok(answer_of("reward", whole_row(&reward)))
}

/// `DELETE /economy/tower/rewards/{reward_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(RewardInPath { reward_id }): Path<RewardInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let reward = find(db, &data_id, &reward_id).await?;
    Entity::delete_by_id(reward_id).exec(db).await?;

    let action = "Suppression récompense de Tour";
    record_write(&engine, &member, "Manuel", action, &reward).await;
    Ok(answer_of("success", true))
}
