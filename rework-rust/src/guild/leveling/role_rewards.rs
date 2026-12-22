//! `/leveling/rewards`: the role a member gets on reaching a level. They
//! belong to the server itself, even inside a network.
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use serde_json::json;

use crate::{
    common::{bot_cache::forget_server_at_once, request::JsonBody, response::Failure},
    entities::level_role_reward::{ActiveModel, Column, Entity},
    guild::{
        access::{InGuild, Own},
        features::sections::{self, Sections},
    },
};

/// The module, and its section.
const LEVELING: &str = "leveling";

#[derive(Deserialize)]
pub struct RewardInPath {
    reward_id: String,
}

fn refused(status: StatusCode, why: &'static str) -> Failure {
    Failure::refused(status, &t(why))
}

/// Refuses a server where levels are off, and a member who is neither an
/// administrator nor given the right the change asks for: "Delete" to remove
/// a reward, "Configure" to add one.
async fn enter(db: &ADb, member: &InGuild, is_removal: bool) -> Result<(), Failure> {
    let rights = Sections::of(db, member, LEVELING).await?.rights(LEVELING);
    let may = if is_removal {
        rights.can_delete
    } else {
        rights.can_configure
    };
    if member.access.can_manage_settings() || may {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// `POST /leveling/rewards`: `{ level, roleId }`. A level gives one role.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, false).await?;
    let level = sent
        .get("level")
        .and_then(|level| level.as_i64())
        .and_then(|level| i32::try_from(level).ok())
        .filter(|level| *level != 0);
    let role_id = sent
        .get("roleId")
        .and_then(|role| role.as_str())
        .filter(|role| !role.is_empty());
    let (Some(level), Some(role_id)) = (level, role_id) else {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.level_reward_incomplete",
        ));
    };

    let taken = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::Level.eq(level))
        .count(db)
        .await?;
    if taken > 0 {
        return Err(refused(StatusCode::CONFLICT, "api.level_reward_taken"));
    }
    let reward = ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        level: Set(level),
        role_id: Set(role_id.to_string()),
        ..Default::default()
    }
    .insert(db)
    .await?;

    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "reward": {
        "id": reward.id,
        "guildId": reward.guild_id,
        "level": reward.level,
        "roleId": reward.role_id,
    } }))
    .into_response())
}

/// `DELETE /leveling/rewards/{reward_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RewardInPath { reward_id }): Path<RewardInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, true).await?;

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(reward_id))
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(refused(StatusCode::NOT_FOUND, "api.level_reward_not_found"));
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}
