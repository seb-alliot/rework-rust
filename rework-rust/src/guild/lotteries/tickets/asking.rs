//! Tickets paid outside Discord: the staff is asked, and nothing counts before it accepts.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::{
    Clicker, Refusal, Stopped,
    counting::{self, Until},
    kept,
};
use crate::{requests, stored::Offer};
use base_bot::told::live_updates::{self, tell_pages};
use entities_games::{lottery::Model, lottery_entry as entry, lottery_purchase as purchase};

/// Keeps the request of the member, one at a time and within the limits, then shows it to
/// the staff.
pub(super) async fn ask(
    db: &ADb,
    lottery: &Model,
    offer: &Offer<'_>,
    clicker: &Clicker<'_>,
) -> Result<(), Stopped> {
    let (lottery_id, user_id) = (lottery.id.as_str(), clicker.user_id);
    let tickets = offer.terms.tickets();

    let transaction = db.begin().await?;
    // Held though nothing is added: two clicks at once don't both ask.
    let held = counting::hold(&transaction, lottery_id, 0, Until::ItsEnd).await?;
    let waiting = search!(purchase::Entity =>
        LotteryId eq lottery_id, UserId eq user_id, Status eq "PENDING")
    .into_select()
    .count(&transaction)
    .await?;
    if waiting > 0 {
        return Err(Refusal::AlreadyAsked.into());
    }
    let owned = search!(entry::Entity => LotteryId eq lottery_id, UserId eq user_id)
        .into_select()
        .one(&transaction)
        .await?;
    counting::check_left(&held, tickets)?;
    let owned = owned.map_or(0, |entry| entry.tickets);
    counting::check_held(&held, owned.saturating_add(tickets))?;
    let request = kept(lottery, offer, user_id, "PENDING")
        .insert(&transaction)
        .await?;
    transaction.commit().await?;

    tell_pages(&lottery.guild_id, live_updates::LOTTERIES);
    requests::post_notice(db, lottery, &request, clicker.lang).await;
    Ok(())
}
