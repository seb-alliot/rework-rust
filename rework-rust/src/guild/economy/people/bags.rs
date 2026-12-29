//! What the players own.
use runique::prelude::*;
use runique::sea_orm::ExprTrait;
use sea_query::{Func, OnConflict};

use entities_games::rpg_inventory_item::{ActiveModel, Column, Entity};

/// Adds plain copies of an item to the bag of a player.
pub(crate) async fn add(
    db: &impl ConnectionTrait,
    profile_id: &str,
    item_id: &str,
    quantity: i32,
) -> Result<(), DbErr> {
    // An old line below zero starts again from zero: what is given would only
    // fill the hole.
    let held = Expr::col((Entity, Column::Quantity));
    let held = Func::greatest([held, Expr::val(0)]);
    Entity::insert(ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        rpg_profile_id: Set(profile_id.to_string()),
        item_id: Set(item_id.to_string()),
        quantity: Set(quantity),
    })
    .on_conflict(
        OnConflict::columns([Column::RpgProfileId, Column::ItemId])
            .value(Column::Quantity, Expr::expr(held).add(quantity))
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    Ok(())
}
