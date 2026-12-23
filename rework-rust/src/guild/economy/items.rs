//! `GET /economy/items`: the items of the shop, those of the server and
//! those the game ships with, which belong to no server.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{enter, reward_checks::items_of};
use crate::{
    common::response::Failure,
    entities::rpg_item::{Column, Entity, Model},
    guild::{access::InGuild, network::data_server},
};

pub(super) fn shown(item: &Model) -> Value {
    json!({
        "id": item.id,
        "guildId": item.guild_id,
        "name": item.name,
        "description": item.description,
        "emoji": item.emoji,
        "type": item.kind,
        "atkBonus": item.atk_bonus,
        "defBonus": item.def_bonus,
        "spdBonus": item.spd_bonus,
        "hpBonus": item.hp_bonus,
        "hpRestore": item.hp_restore,
        "energyRestore": item.energy_restore,
        "raidAssaultBonus": item.raid_assault_bonus,
        "enchantId": item.enchant_id,
        "enchantTier": item.enchant_tier,
        "rarity": item.rarity,
        "levelRequired": item.level_required,
        "levelXpReward": item.level_xp_reward,
        "clanPointsReward": item.clan_points_reward,
        "price": item.price,
        "purchasable": item.purchasable,
        "blackMarketEligible": item.black_market_eligible,
        "salvageable": item.salvageable,
    })
}

/// `GET /economy/items`, the cheapest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let items = Entity::find()
        .filter(items_of(&data_id))
        .order_by_asc(Column::Price)
        .all(db)
        .await?;
    let items: Vec<Value> = items.iter().map(shown).collect();
    Ok(Json(json!({ "items": items })).into_response())
}
