//! `GET /economy/items`: the items of the shop, those of the server and
//! those the game ships with, which belong to no server.
use runique::prelude::Serialize;
use runique::prelude::*;

use crate::{enter, rewards::reward_checks::items_of};
use base_web::response::Failure;
use entities_games::rpg_item::{Column, Entity, Model};
use guild_core::{access::InGuild, network::data_server_of};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownItem<'a> {
    pub id: &'a str,
    pub guild_id: Option<&'a str>,
    pub name: &'a str,
    pub description: &'a str,
    pub emoji: &'a str,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub atk_bonus: i32,
    pub def_bonus: i32,
    pub spd_bonus: i32,
    pub hp_bonus: i32,
    pub hp_restore: i32,
    pub energy_restore: i32,
    pub raid_assault_bonus: i32,
    pub enchant_id: Option<&'a str>,
    pub enchant_tier: i32,
    pub rarity: &'a str,
    pub level_required: i32,
    pub level_xp_reward: i32,
    pub clan_points_reward: i32,
    pub price: i32,
    pub purchasable: bool,
    pub black_market_eligible: bool,
    pub salvageable: bool,
}

pub(crate) fn item_as_json(item: &Model) -> ShownItem<'_> {
    ShownItem {
        id: &item.id,
        guild_id: item.guild_id.as_deref(),
        name: &item.name,
        description: &item.description,
        emoji: &item.emoji,
        kind: &item.kind,
        atk_bonus: item.atk_bonus,
        def_bonus: item.def_bonus,
        spd_bonus: item.spd_bonus,
        hp_bonus: item.hp_bonus,
        hp_restore: item.hp_restore,
        energy_restore: item.energy_restore,
        raid_assault_bonus: item.raid_assault_bonus,
        enchant_id: item.enchant_id.as_deref(),
        enchant_tier: item.enchant_tier,
        rarity: &item.rarity,
        level_required: item.level_required,
        level_xp_reward: item.level_xp_reward,
        clan_points_reward: item.clan_points_reward,
        price: item.price,
        purchasable: item.purchasable,
        black_market_eligible: item.black_market_eligible,
        salvageable: item.salvageable,
    }
}

#[derive(Serialize)]
pub struct ItemsAnswer<'a> {
    pub items: Vec<ShownItem<'a>>,
}

/// `GET /economy/items`, the cheapest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let items = Entity::find()
        .filter(items_of(&data_id))
        .order_by_asc(Column::Price)
        .all(db)
        .await?;
    let items: Vec<_> = items.iter().map(item_as_json).collect();
    Ok(Json(ItemsAnswer { items }).into_response())
}
