//! `/ticket`, which the staff types in the channel of a ticket.
// Bot: ticket.ts, `execute` and `autocomplete`.
mod archives;
mod claim;
mod closing;
mod delete;
mod deletion_lock;
mod follow_up;
mod participants;
mod rename;
mod reopen;
mod types;

pub use types::complete;

use runique::prelude::tracing;

use super::{
    answers::tell_text,
    opening,
    outside::{ai, github},
    ticket_here::TicketHere,
};
use discord_shared::{checks::failures::Failed, sending::calls::CommandCall};
use guild_tickets::cycle::NotDone;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let path = call.path();
    if path == ["open"] {
        return opening::command::open(call).await;
    }
    // Bot: a thread holds a ticket too, but its command never answered there.
    let is_in_thread = call.place().is_none_or(|place| place.is_thread);
    if call.guild_id.is_none() || is_in_thread {
        return tell_text(call, "c7_ticket_err_not_text_channel").await;
    }
    let Some(here) = TicketHere::of_command(call).await? else {
        return Ok(());
    };
    match path.as_slice() {
        ["claim"] => claim::claim(call, &here).await,
        ["info"] => claim::show_member(call, &here).await,
        ["close"] => closing::close(call, &here).await,
        ["reopen"] => reopen::reopen(call, here).await,
        ["delete"] => delete::delete(call, here).await,
        ["archive"] => archives::archive(call, here).await,
        ["unarchive"] => archives::unarchive(call, here).await,
        ["lock"] => deletion_lock::lock(call, here).await,
        ["unlock"] => deletion_lock::unlock(call, here).await,
        ["add"] => participants::add(call, &here).await,
        ["remove"] => participants::remove(call, &here).await,
        ["rename"] => rename::rename(call, &here).await,
        ["move"] => types::pass(call, here).await,
        ["close-request"] => closing::ask_to_close(call, &here).await,
        ["pause"] => follow_up::pause(call, &here).await,
        ["resume"] => follow_up::resume(call, &here).await,
        ["note"] => follow_up::note(call, &here).await,
        ["rate"] => follow_up::ask_for_mark(call, &here).await,
        ["issue"] => github::command::issue(call, &here).await,
        ["summarize"] => ai::command::summarize(call, &here).await,
        ["draft"] => ai::command::draft(call, &here).await,
        ["translate"] => ai::command::translate(call, &here).await,
        _ => tell_text(call, "c7_ticket_err_unknown_subcommand").await,
    }
}

/// What may be told of a step that wasn't done; the rest is only logged.
fn told_of(why: NotDone) -> Option<String> {
    match why {
        NotDone::Refused(why) => Some(why),
        NotDone::Failed(why) => {
            tracing::error!(why, "commande de ticket non faite");
            None
        }
    }
}
