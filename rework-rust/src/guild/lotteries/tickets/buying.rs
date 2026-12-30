//! A click on an offer: its tickets are paid and count at once, or are asked of the staff
//! when they are paid outside Discord.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{
    Clicker, Refusal, Stopped, asking,
    counting::{self, Counted, Until},
    kept, payment,
    showing::chance,
};
use crate::{
    announcement::{self, Words},
    stored::{self, FREE, Offer, Terms},
};
use entities_games::{lottery::Model, lottery_purchase as purchase, rpg_profile};
use guild_core::network::data_server_of;

/// Takes the offer at the place `offer_at` for the member; gives what to tell them.
pub async fn buy(
    db: &ADb,
    clicker: &Clicker<'_>,
    lottery_id: &str,
    offer_at: usize,
) -> Result<String, DbErr> {
    let gone = || announcement::say(clicker.lang, "lottery_buy_gone", &[]);
    let Some(lottery) = clicker.lottery(db, lottery_id).await? else {
        return Ok(gone());
    };
    if let Some(told) = clicker.lacks_role(&lottery) {
        return Ok(told);
    }
    let offers = stored::offers(&lottery.offers);
    let Some(offer) = offers.get(offer_at) else {
        return Ok(gone());
    };
    let named = std::slice::from_ref(offer);
    let words = Words::read(db, &lottery.guild_id, clicker.lang, named, &[]).await?;
    if let Some(refusal) = payment::refusal(db, &lottery, &offer.terms).await? {
        return Ok(why_not(refusal, &lottery, offer, &words));
    }

    let taken = if let Terms::Custom { label, .. } = offer.terms {
        let asked = asking::ask(db, &lottery, offer, clicker).await;
        asked.map(|()| {
            let tickets = words.number(offer.terms.tickets().into());
            let values = [("tickets", tickets.as_str()), ("cost", label)];
            words.say("lottery_request_sent", &values)
        })
    } else {
        let counted = pay_and_count(db, &lottery, offer, clicker.user_id).await;
        counted.map(|counted| {
            counting::tell(&lottery, clicker.user_id, offer.terms.tickets(), &counted);
            announcement::refresh_later(db, &lottery.id);
            let held = words.number(counted.held.into());
            let total = words.number(counted.total.into());
            let chance = chance(counted.held, counted.total, clicker.lang);
            let values = [("held", &*held), ("total", &*total), ("chance", &*chance)];
            words.say("lottery_buy_success", &values)
        })
    };
    Ok(match taken {
        Ok(told) => told,
        Err(Stopped::Refused(refusal)) => why_not(refusal, &lottery, offer, &words),
        Err(Stopped::Failed(error)) => {
            let user_id = clicker.user_id;
            tracing::error!(%error, lottery_id, user_id, "tickets de loterie non pris");
            words.say("lottery_buy_failed", &[])
        }
    })
}

/// Counts the tickets and takes their price, all or nothing. The lottery is held first,
/// then the character of the member: always in this order.
async fn pay_and_count(
    db: &ADb,
    lottery: &Model,
    offer: &Offer<'_>,
    user_id: &str,
) -> Result<Counted, Stopped> {
    let tickets = offer.terms.tickets();
    let data_id = data_server_of(db, &lottery.guild_id, rpg_profile::Entity).await;

    let transaction = db.begin().await?;
    let held = counting::hold(&transaction, &lottery.id, tickets, Until::ItsEnd).await?;
    counting::check_left(&held, 0)?;
    let counted = counting::add_to_member(&transaction, &held, user_id, tickets).await?;
    if matches!(offer.terms, Terms::Free { .. }) {
        // Two clicks at once: the second waited for the lottery, and sees the first.
        let taken = search!(purchase::Entity =>
            LotteryId eq lottery.id.as_str(), UserId eq user_id, OfferKind eq FREE)
        .into_select()
        .count(&transaction)
        .await?;
        if taken > 0 {
            return Err(Refusal::FreeTaken.into());
        }
    }
    payment::take(&transaction, &data_id, user_id, &offer.terms).await?;
    let row = kept(lottery, offer, user_id, "PAID");
    purchase::Entity::insert(row)
        .exec_without_returning(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(counted)
}

fn why_not(refusal: Refusal, lottery: &Model, offer: &Offer<'_>, words: &Words) -> String {
    let cost = || words.cost(&offer.terms).unwrap_or_default();
    match refusal {
        Refusal::Closed => words.say("lottery_buy_closed", &[]),
        Refusal::SoldOut => words.say("lottery_buy_sold_out", &[]),
        Refusal::Limit => {
            let most = words.number(lottery.max_tickets_per_member.into());
            words.say("lottery_buy_limit", &[("max", &most)])
        }
        Refusal::NoCoins => words.say("lottery_buy_no_coins", &[("cost", &cost())]),
        Refusal::NoItems => words.say("lottery_buy_no_items", &[("cost", &cost())]),
        Refusal::ItemGone => words.say("lottery_buy_item_gone", &[]),
        Refusal::GameOff => words.say("lottery_buy_rpg_off", &[]),
        Refusal::EconomyOff => words.say("lottery_buy_economy_off", &[]),
        Refusal::FreeTaken => words.say("lottery_buy_free_taken", &[]),
        Refusal::AlreadyAsked => words.say("lottery_request_pending", &[]),
        Refusal::AlreadyDecided => words.say("lottery_request_handled", &[]),
    }
}
