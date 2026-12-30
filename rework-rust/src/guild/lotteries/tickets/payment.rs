//! Paying tickets with what a member has in the game.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use super::{Refusal, Stopped};
use crate::stored::Terms;
use base_database::db::read_column;
use entities_games::{
    economy_config, lottery::Model, rpg_inventory_item as owned, rpg_item_instance as copy,
    rpg_profile as player,
};
use guild_core::network::data_server_of;
use guild_progression::{belongings, coins, is_running};

const ECONOMY: &str = "economy";

/// What keeps the offer from being paid on this server, whoever pays.
pub(super) async fn refusal(
    db: &ADb,
    lottery: &Model,
    terms: &Terms<'_>,
) -> Result<Option<Refusal>, DbErr> {
    let item_id = match terms {
        Terms::Free { .. } | Terms::Custom { .. } => return Ok(None),
        Terms::Coins { .. } => None,
        Terms::Item { item_id, .. } => Some(*item_id),
    };
    if !is_running(db, &lottery.guild_id, ECONOMY).await? {
        return Ok(Some(Refusal::EconomyOff));
    }
    let Some(item_id) = item_id else {
        return Ok(None);
    };
    let data_id = data_server_of(db, &lottery.guild_id, economy_config::Entity).await;
    let owner = (economy_config::Column::GuildId, data_id.as_str());
    let has_game =
        read_column::<economy_config::Entity, bool>(db, economy_config::Column::RpgEnabled, owner);
    if has_game.await? != Some(true) {
        return Ok(Some(Refusal::GameOff));
    }
    let known = belongings::known_items(db, &data_id, &[item_id]).await?;
    Ok(known.is_empty().then_some(Refusal::ItemGone))
}

/// Takes the price of the offer, in the transaction that counts its tickets. `data_id` is
/// the server whose data is used.
pub(super) async fn take(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
    terms: &Terms<'_>,
) -> Result<(), Stopped> {
    match terms {
        Terms::Free { .. } | Terms::Custom { .. } => {}
        // One write that asks for the balance: it holds the character by itself.
        Terms::Coins { coins: price, .. } => {
            if !coins::pay(transaction, data_id, user_id, *price).await? {
                return Err(Refusal::NoCoins.into());
            }
        }
        Terms::Item {
            item_id, quantity, ..
        } => {
            let quantity = i32::try_from(*quantity).unwrap_or(i32::MAX);
            if !take_items(transaction, data_id, user_id, item_id, quantity).await? {
                return Err(Refusal::NoItems.into());
            }
        }
    }
    Ok(())
}

/// Takes plain copies of an item out of the bag of the member; `false`, and nothing taken,
/// when they have too few. A forged copy never goes, nor the one they wear.
// Bot: rpgInventoryWrites.ts, `takeInventoryQuantity`.
async fn take_items(
    transaction: &DatabaseTransaction,
    data_id: &str,
    user_id: &str,
    item_id: &str,
    quantity: i32,
) -> Result<bool, DbErr> {
    type Worn = Option<String>;
    /// The character, and what is in each of its slots.
    type Character = (String, Worn, Worn, Worn, Worn, Worn);

    // Held before its bag is read, as everywhere in the game.
    let character: Option<Character> = player::Entity::find()
        .select_only()
        .columns([
            player::Column::Id,
            player::Column::WeaponId,
            player::Column::ArmorId,
            player::Column::AccessoryId,
            player::Column::Accessory2Id,
            player::Column::Accessory3Id,
        ])
        .filter(player::Column::GuildId.eq(data_id))
        .filter(player::Column::UserId.eq(user_id))
        .lock_exclusive()
        .into_tuple()
        .one(transaction)
        .await?;
    let Some((character_id, weapon, armor, first, second, third)) = character else {
        return Ok(false);
    };
    let slots = [weapon, armor, first, second, third];
    let is_worn = slots.iter().flatten().any(|worn| worn == item_id);

    let in_bag: Option<i32> = owned::Entity::find()
        .select_only()
        .column(owned::Column::Quantity)
        .filter(owned::Column::RpgProfileId.eq(character_id.as_str()))
        .filter(owned::Column::ItemId.eq(item_id))
        .into_tuple()
        .one(transaction)
        .await?;
    // The copies forged or enchanted, and whether each is the one worn.
    let forged: Vec<bool> = copy::Entity::find()
        .select_only()
        .column(copy::Column::Equipped)
        .filter(copy::Column::RpgProfileId.eq(character_id.as_str()))
        .filter(copy::Column::ItemId.eq(item_id))
        .into_tuple()
        .all(transaction)
        .await?;
    let in_bag = usize::try_from(in_bag.unwrap_or(0)).unwrap_or(0);
    let wears_plain = is_worn && !forged.contains(&true);
    let free = in_bag
        .saturating_sub(forged.len())
        .saturating_sub(usize::from(wears_plain));
    if free < usize::try_from(quantity).unwrap_or(usize::MAX) {
        return Ok(false);
    }

    let taken = owned::Entity::update_many()
        .col_expr(
            owned::Column::Quantity,
            runique::sea_orm::ExprTrait::sub(Expr::col(owned::Column::Quantity), quantity),
        )
        .filter(owned::Column::RpgProfileId.eq(character_id.as_str()))
        .filter(owned::Column::ItemId.eq(item_id))
        .filter(owned::Column::Quantity.gte(quantity))
        .exec(transaction)
        .await?;
    if taken.rows_affected == 0 {
        return Ok(false);
    }
    // By what is left now: the spoils of a fight are added without holding the character.
    owned::Entity::delete_many()
        .filter(owned::Column::RpgProfileId.eq(character_id.as_str()))
        .filter(owned::Column::ItemId.eq(item_id))
        .filter(owned::Column::Quantity.lte(0))
        .exec(transaction)
        .await?;
    Ok(true)
}
