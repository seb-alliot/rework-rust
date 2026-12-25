//! `PUT` and `DELETE /economy/fish/rewards/{tier}`: what filling a step of
//! the fish book gives on a server.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::ActiveValue;

use super::fish::BOOK;
use crate::{
    enter,
    formulaires::FishBookReward,
    record_write, refused,
    rewards::reward_checks::{check_items, check_role, check_titles},
};
use base::common::{
    database::db::create_or_change,
    web::{request::JsonBody, response::Failure},
};
use entities_games::rpg_fish_book_reward::{ActiveModel, Column, Entity};
use guild_core::{access::InGuild, network::data_server};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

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
    let data_id = data_server(db, &member.guild_id).await;
    let columns = FishBookReward::read(&body);
    let named = |column: &ActiveValue<Option<String>>| column.try_as_ref().cloned().flatten();
    let (item, title_id) = (named(&columns.item_name), named(&columns.title_id));
    check_items(db, &member, &data_id, item.as_deref().as_slice()).await?;
    check_titles(db, &data_id, title_id.as_deref().as_slice()).await?;
    if let Some(role_id) = named(&columns.role_id).as_deref() {
        check_role(db, &member, role_id).await?;
    }

    let row = ActiveModel {
        guild_id: Set(data_id),
        tier: Set(tier.clone()),
        ..columns
    };
    let reward = create_or_change(db, row, &[Column::GuildId, Column::Tier]).await?;

    let (coins, xp) = (reward.coin_reward, reward.xp_reward);
    let details = format!("{tier} : {coins} pièces, {xp} XP");
    let action = "Récompense carnet de pêche";
    record_write(&engine, &member, "Manuel", action, &details).await;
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
    record_write(&engine, &member, "Manuel", action, &tier).await;
    Ok(Json(json!({ "success": true })).into_response())
}
