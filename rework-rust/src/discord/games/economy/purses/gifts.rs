//! `/give-coins` and `/give-item`: what members give each other.
use runique::{prelude::*, sea_orm::TransactionTrait};

use super::{
    answers::{Answered, AtServer, Said},
    typed::{AMOUNT, Typed},
};
use base_discord::requests::messages::Message;
use discord_game_screens::Seat;
use discord_shared::{screens::embeds, sending::calls::CommandCall};
use entities_games::rpg_item::Model as Item;
use guild_progression::{
    players::{
        Character, Playing,
        bag::{Bag, Taken},
        slots::Wears,
    },
    purses::Purse,
    refusals::{Refusal, Stopped},
};

pub struct GiveCoins;

impl Answered for GiveCoins {
    const FAILURE: (&'static str, &'static str) =
        ("b5_givecoins_failed_title", "b5_givecoins_failed_desc");
    const TITLES: &'static [(&'static str, &'static str)] = &[
        ("b5_givecoins_to_bot", "b5_err_title"),
        ("b5_givecoins_to_self", "b5_err_title"),
    ];

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let receiver_id = call.named_member("b5_givecoins_to_bot")?;
        if receiver_id == call.user_id {
            return Err(Refusal::of("b5_givecoins_to_self", &[]).into());
        }
        let amount = call.whole(AMOUNT).unwrap_or(0);
        let left = seat.transfer(&receiver_id, amount).await?;
        let given: [(&str, &str); 5] = [
            ("amount", &amount.to_string()),
            ("emoji", &seat.settings().currency_emoji),
            ("user", &format!("<@{receiver_id}>")),
            ("senderBalance", &left.giver.to_string()),
            ("receiverBalance", &left.receiver.to_string()),
        ];
        let title = seat.said("b5_givecoins_success_title");
        let told = seat.said_with("b5_givecoins_success_desc", &given);
        let embed = embeds::success(call.lang, &title, told).await;
        Ok(Said::ToAll(Message::embed(embed)))
    }
}

pub struct GiveItem;

impl Answered for GiveItem {
    const FAILURE: (&'static str, &'static str) =
        ("b2_giveitem_failed_title", "b2_giveitem_failed_desc");
    const TITLES: &'static [(&'static str, &'static str)] = &[
        ("b2_giveitem_to_bot", "b2_err_title"),
        ("b2_giveitem_to_self", "b2_err_title"),
    ];

    async fn answer(call: &CommandCall, seat: &Seat<'_>) -> Result<Said, Stopped> {
        let receiver_id = call.named_member("b2_giveitem_to_bot")?;
        if receiver_id == call.user_id {
            return Err(Refusal::of("b2_giveitem_to_self", &[]).into());
        }
        let (item_id, quantity) = call.items()?;
        let item = move_item(seat, &receiver_id, item_id, quantity).await?;
        let given: [(&str, &str); 4] = [
            ("quantity", &quantity.to_string()),
            ("emoji", &item.emoji),
            ("name", &item.name),
            ("user", &format!("<@{receiver_id}>")),
        ];
        let title = seat.said("b2_giveitem_success_title");
        let told = seat.said_with("b2_giveitem_success_desc", &given);
        let embed = embeds::success(call.lang, &title, told).await;
        Ok(Said::ToAll(Message::embed(embed)))
    }
}

/// Moves plain copies of an item from a bag to another. Neither the one worn nor a forged
/// one is given: a forge paid once would go round the server.
async fn move_item(
    seat: &Seat<'_>,
    receiver_id: &str,
    item_id: &str,
    quantity: i32,
) -> Result<Item, Stopped> {
    let giver = seat.player().await?;
    let receiver = seat.member(receiver_id).player().await?;
    let transaction = seat.db().begin().await?;
    // Always in the same order: two members giving to each other would otherwise each wait
    // for the other.
    let mut both = [giver.id.as_str(), receiver.id.as_str()];
    both.sort_unstable();
    for profile_id in both {
        profile_id.hold(&transaction).await?;
    }
    if giver.held(&transaction, item_id).await?.quantity < quantity {
        return Err(Refusal::of("eco_err_give_not_enough", &[]).into());
    }
    let taken = giver
        .take(&transaction, item_id, quantity, Taken::Plain)
        .await?;
    let Some(line) = taken else {
        let is_worn = giver.hold(&transaction).await?.slot_of(item_id).is_some();
        let why = if is_worn {
            "eco_err_give_equipped"
        } else {
            "eco_err_give_forged"
        };
        return Err(Refusal::of(why, &[]).into());
    };
    receiver.put(&transaction, item_id, quantity).await?;
    transaction.commit().await?;
    Ok(line.item)
}
