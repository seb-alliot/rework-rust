//! `PUT` and `DELETE /economy/fish/rewards/{tier}`: what filling a step of
//! the fish book gives on a server.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    enter,
    fish::BOOK,
    refused,
    reward_checks::{check_items, check_role, check_titles},
    written,
};
use crate::{
    common::{
        db::create_or_change,
        format::is_discord_id,
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, text},
    },
    entities::rpg_fish_book_reward::{ActiveModel, Column, Entity},
    guild::{access::InGuild, network::data_server},
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const MOST_REWARD: i32 = 1_000_000;
const MOST_CLAN_POINTS: i32 = 100_000;

#[derive(Deserialize)]
pub struct StepInPath {
    tier: String,
}

fn check_known(tier: &str) -> Result<(), Failure> {
    if BOOK.iter().any(|(known, ..)| *known == tier) {
        Ok(())
    } else {
        Err(refused(WRONG, "api.game_fish_step_unknown"))
    }
}

/// `PUT /economy/fish/rewards/{tier}`.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(StepInPath { tier }): Path<StepInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    check_known(&tier)?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let filled = |name: &str| Some(text(body.get(name))).filter(|value| !value.is_empty());
    let (item, title_id) = (filled("itemName"), filled("titleId"));
    let role_id = filled("roleId").filter(|id| is_discord_id(id));
    let data_id = data_server(db, &member.guild_id).await;
    check_items(db, &member, &data_id, item.as_slice()).await?;
    check_titles(db, &data_id, title_id.as_slice()).await?;
    if let Some(role_id) = role_id {
        check_role(db, &member, role_id).await?;
    }

    let row = ActiveModel {
        guild_id: Set(data_id),
        tier: Set(tier.clone()),
        coin_reward: Set(clamped(body.get("coinReward"), 0..=MOST_REWARD, 0)),
        xp_reward: Set(clamped(body.get("xpReward"), 0..=MOST_REWARD, 0)),
        clan_points: Set(clamped(body.get("clanPoints"), 0..=MOST_CLAN_POINTS, 0)),
        item_name: Set(item.map(str::to_string)),
        role_id: Set(role_id.map(str::to_string)),
        title_id: Set(title_id.map(str::to_string)),
        ..Default::default()
    };
    let reward = create_or_change(db, row, &[Column::GuildId, Column::Tier]).await?;

    let (coins, xp) = (reward.coin_reward, reward.xp_reward);
    let details = format!("{tier} : {coins} pièces, {xp} XP");
    let action = "Récompense carnet de pêche";
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({
        "reward": {
            "coinReward": coins,
            "xpReward": xp,
            "clanPoints": reward.clan_points,
            "itemName": reward.item_name,
            "roleId": reward.role_id,
            "titleId": reward.title_id,
        },
    }))
    .into_response())
}

/// `DELETE /economy/fish/rewards/{tier}`: gives the step its usual reward
/// back.
pub async fn reset(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(StepInPath { tier }): Path<StepInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    check_known(&tier)?;
    let data_id = data_server(db, &member.guild_id).await;
    Entity::delete_many()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Tier.eq(tier.as_str()))
        .exec(db)
        .await?;

    let action = "Réinitialisation récompense carnet de pêche";
    written(&engine, &member, "Manuel", action, &tier).await;
    Ok(Json(json!({ "success": true })).into_response())
}
