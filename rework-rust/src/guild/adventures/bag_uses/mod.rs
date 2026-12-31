//! What a player does with an item of their bag: wear, drink, sell, take apart, keep
//! (`economyService.ts`, `rpgProgressionService.ts`).
pub mod drinking;
mod parting;
mod raid_assaults;
pub mod salvage;
pub mod selling;
pub mod wearing;

use runique::prelude::*;
use runique::sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use entities_games::{
    rpg_inventory_item as owned,
    rpg_item::{self as item, Model as Item},
    rpg_profile::{ActiveModel, Model as Player},
};
use guild_progression::players::{Character, Playing};

/// All that a bag holds: each item, and how many of it.
pub async fn contents(
    db: &impl ConnectionTrait,
    player: &Player,
) -> Result<Vec<(Item, i32)>, DbErr> {
    let lines = owned::Entity::find()
        .find_also_related(item::Entity)
        .filter(owned::Column::RpgProfileId.eq(player.id.as_str()))
        .filter(owned::Column::Quantity.gt(0))
        .all(db)
        .await?;
    let lines = lines.into_iter();
    Ok(lines
        .filter_map(|(line, item)| Some((item?, line.quantity)))
        .collect())
}

/// Keeps the item among the favourites, or no longer does.
pub async fn toggle_favorite(player: &impl Playing, item_id: &str) -> Result<(), DbErr> {
    let known = player.player().await?;
    let transaction = player.db().begin().await?;
    let held = known.hold(&transaction).await?;
    let mut favorites = held.favorite_item_ids.unwrap_or_default();
    let count = favorites.len();
    favorites.retain(|id| id != item_id);
    if favorites.len() == count {
        favorites.push(item_id.to_string());
    }
    let row = ActiveModel {
        id: Unchanged(held.id),
        favorite_item_ids: Set(Some(favorites)),
        ..Default::default()
    };
    row.update(&transaction).await?;
    transaction.commit().await
}
