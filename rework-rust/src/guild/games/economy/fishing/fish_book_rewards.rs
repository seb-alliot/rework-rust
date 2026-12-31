//! `PUT` and `DELETE /economy/fish/rewards/{tier}`: what filling a step of
//! the fish book gives on a server.
use runique::prelude::*;

use super::fish::BOOK;
use crate::{
    enter,
    formulaires::FishBookReward,
    record_write,
    rewards::reward_checks::{check_items, check_role, check_titles, named},
};
use base_database::db::create_or_change;
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use entities_games::rpg_fish_book_reward::{ActiveModel, Column, Entity};
use guild_core::{access::InGuild, network::data_server_of};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

#[derive(Deserialize)]
pub struct StepInPath {
    tier: String,
}

fn check_known(tier: &str) -> Result<(), Failure> {
    if BOOK.iter().any(|(known, ..)| *known == tier) {
        Ok(())
    } else {
        Err(Failure::because(WRONG, "api.game_fish_step_unknown"))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WrittenReward<'a> {
    pub coin_reward: i32,
    pub xp_reward: i32,
    pub clan_points: i32,
    pub item_name: Option<&'a str>,
    pub role_id: Option<&'a str>,
    pub title_id: Option<&'a str>,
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
        return Err(Failure::because(WRONG, "api.body_missing"));
    }
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let columns = FishBookReward::read(&body);
    check_items(db, &member, &data_id, named(&columns.item_name).as_slice()).await?;
    check_titles(db, &data_id, named(&columns.title_id).as_slice()).await?;
    if let Some(role_id) = named(&columns.role_id) {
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
    let written = WrittenReward {
        coin_reward: coins,
        xp_reward: xp,
        clan_points: reward.clan_points,
        item_name: reward.item_name.as_deref(),
        role_id: reward.role_id.as_deref(),
        title_id: reward.title_id.as_deref(),
    };
    Ok(answer_of("reward", written))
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
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    Entity::delete_many()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Tier.eq(tier.as_str()))
        .exec(db)
        .await?;

    let action = "Réinitialisation récompense carnet de pêche";
    record_write(&engine, &member, "Manuel", action, &tier).await;
    Ok(answer_of("success", true))
}
