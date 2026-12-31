//! `/remove-coins`, `/remove-item` and `/spawn-item`: what the staff corrects by hand.
//! Nothing here counts as gained or spent.
use runique::{prelude::*, sea_orm::TransactionTrait};

use super::{
    answers::{Answered, AtServer, Said},
    typed::{AMOUNT, Typed},
};
use base_discord::requests::messages::Message;
use discord_game_screens::Seat;
use discord_shared::{screens::embeds, sending::calls::CommandCall};
use entities_games::{
    rpg_item::{Entity as Items, Model as Item},
    rpg_profile::Column as Profile,
};
use guild_economy::{many_rows::unequipped, rewards::reward_checks::items_of};
use guild_progression::{
    coins,
    players::{
        Character, Playing,
        bag::{Bag, Taken},
    },
    refusals::{Refusal, Stopped},
};

pub struct RemoveCoins;

impl Answered for RemoveCoins {
    const FAILURE: (&'static str, &'static str) = ("b5_err_title", "b5_removecoins_error");

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let user_id = call.named_member("b5_removecoins_bot_target")?;
        let asked = call.whole(AMOUNT).unwrap_or(0);
        if asked <= 0 {
            return Err(Refusal::of("eco_err_amount_positive", &[]).into());
        }
        let (removed, left) = remove_coins(seat, &user_id, asked).await?;
        let done: [(&str, &str); 4] = [
            ("amount", &removed.to_string()),
            ("emoji", &seat.settings().currency_emoji),
            ("user", &format!("<@{user_id}>")),
            ("newBalance", &left.to_string()),
        ];
        let title = seat.said("b5_removecoins_success_title");
        let told = seat.said_with("b5_removecoins_success_desc", &done);
        let embed = embeds::success(call.lang, &title, told).await;
        Ok(Said::ToAll(Message::embed(embed)))
    }
}

/// Takes what the member has of the coins `asked`: how many were taken, and what is left.
async fn remove_coins(seat: &Seat<'_>, user_id: &str, asked: i32) -> Result<(i32, i32), DbErr> {
    let known = seat.member(user_id).player().await?;
    let transaction = seat.db().begin().await?;
    let balance = known.hold(&transaction).await?.balance;
    let removed = Ord::clamp(balance, 0, asked);
    coins::take_back(&transaction, seat.data_id(), user_id, i64::from(removed)).await?;
    transaction.commit().await?;
    Ok((removed, balance - removed))
}

pub struct RemoveItem;

impl Answered for RemoveItem {
    const FAILURE: (&'static str, &'static str) = ("b5_err_title", "b5_removeitem_error");

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let user_id = call.named_member("b5_removeitem_bot_target")?;
        let (item_id, asked) = call.items()?;
        let (item, removed, left) = remove_item(seat, &user_id, item_id, asked).await?;
        let done: [(&str, &str); 5] = [
            ("quantity", &removed.to_string()),
            ("emoji", &item.emoji),
            ("name", &item.name),
            ("user", &format!("<@{user_id}>")),
            ("remaining", &left.to_string()),
        ];
        let title = seat.said("b5_removeitem_success_title");
        let told = seat.said_with("b5_removeitem_success_desc", &done);
        let embed = embeds::success(call.lang, &title, told).await;
        Ok(Said::ToAll(Message::embed(embed)))
    }
}

/// Takes what the member has of the copies `asked`, the forged ones last: the item, how
/// many were taken, and how many are left. Without any left, the item is taken off too.
async fn remove_item(
    seat: &Seat<'_>,
    user_id: &str,
    item_id: &str,
    asked: i32,
) -> Result<(Item, i32, i32), Stopped> {
    let known = seat.member(user_id).player().await?;
    let transaction = seat.db().begin().await?;
    known.hold(&transaction).await?;
    let owned = known.held(&transaction, item_id).await?.quantity;
    let removed = Ord::min(owned, asked);
    let taken = if removed > 0 {
        known
            .take(&transaction, item_id, removed, Taken::Any)
            .await?
    } else {
        None
    };
    let Some(line) = taken else {
        return Err(Refusal::of("eco_err_target_not_owner", &[]).into());
    };
    let left = line.quantity - removed;
    if left <= 0 {
        unequipped(|slot| slot.eq(item_id))
            .filter(Profile::Id.eq(known.id.as_str()))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok((line.item, removed, left))
}

pub struct SpawnItem;

impl Answered for SpawnItem {
    const FAILURE: (&'static str, &'static str) = ("b3_error_title", "b3_spawnitem_error_desc");

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let user_id = call.named_member("b3_spawnitem_bot_error")?;
        let (item_id, quantity) = call.items()?;
        // One of another server may be named by hand.
        let item = Items::find_by_id(item_id)
            .filter(items_of(seat.data_id()))
            .one(seat.db())
            .await?;
        let Some(item) = item else {
            return Err(Refusal::of("eco_err_item_missing", &[]).into());
        };
        let player = seat.member(&user_id).player().await?;
        player.put(seat.db(), &item.id, quantity).await?;
        let done: [(&str, &str); 4] = [
            ("quantity", &quantity.to_string()),
            ("itemEmoji", &item.emoji),
            ("itemName", &item.name),
            ("userId", &user_id),
        ];
        let title = seat.said("b3_spawnitem_success_title");
        let told = seat.said_with("b3_spawnitem_success_desc", &done);
        let embed = embeds::success(call.lang, &title, told).await;
        Ok(Said::ToAll(Message::embed(embed)))
    }
}
