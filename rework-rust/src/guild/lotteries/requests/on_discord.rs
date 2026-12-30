//! The buttons under the notice of a request, in the channel of the requests.
use runique::prelude::*;

use super::{notices, pending, settle};
use crate::{
    announcement::say,
    tickets::{Clicker, Refusal, Stopped},
};
use base_bot::told::live_updates::{self, tell_pages};

/// What came of a click.
pub struct Decided {
    /// What the staff member is told.
    pub told: String,
    /// Somebody answered the request before: its notice has no use for its buttons.
    pub was_handled: bool,
}

/// Accepts or refuses the request, for a member who may manage the server.
pub async fn decide_on_discord(
    db: &ADb,
    clicker: &Clicker<'_>,
    lottery_id: &str,
    request_id: &str,
    is_accepted: bool,
) -> Result<Decided, DbErr> {
    let told = |name: &str| Decided {
        told: say(clicker.lang, name, &[]),
        was_handled: false,
    };
    let handled = || Decided {
        was_handled: true,
        ..told("lottery_request_handled")
    };
    let Some(lottery) = clicker.lottery(db, lottery_id).await? else {
        return Ok(told("lottery_buy_gone"));
    };
    let Some(request) = pending(db, lottery_id, request_id).await? else {
        return Ok(handled());
    };
    let staff_id = clicker.user_id;
    match settle(db, &lottery, &request, is_accepted, staff_id).await {
        Ok(()) => {}
        Err(Stopped::Failed(error)) => return Err(error),
        Err(Stopped::Refused(refusal)) => {
            return Ok(match refusal {
                Refusal::Closed => told("lottery_buy_closed"),
                Refusal::Limit => told("lottery_request_over_limit"),
                Refusal::SoldOut => told("lottery_buy_sold_out"),
                _ => handled(),
            });
        }
    }
    tell_pages(&lottery.guild_id, live_updates::LOTTERIES);
    notices::tell_decision(db, &lottery, &request, is_accepted, staff_id).await;
    Ok(told(if is_accepted {
        "lottery_request_done_accepted"
    } else {
        "lottery_request_done_rejected"
    }))
}
