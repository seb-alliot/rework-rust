//! What the staff presses in a ticket: taking it, accepting a request, closing, putting
//! away, deleting, and the panel of its answers.
pub mod archive;
pub mod claim;
pub mod close;
pub mod delete;
pub mod deletion_lock;
pub mod macros;
pub mod member_info;
pub mod reopen;
pub mod reply;
pub mod review;
pub mod signature;
mod staff_panel;

use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    sending::calls::{Call, ComponentCall, FormCall},
};
use guild_tickets::cycle::Actor;

use super::{
    answers::{UNKNOWN_TO_BUTTON, tell_text},
    ticket_here::TicketHere,
};

/// Who pressed or sent it.
pub(crate) fn actor(call: &Call) -> Actor<'_> {
    Actor {
        id: &call.user_id,
        username: &call.user.name,
    }
}

/// The ticket at the end of `ticket:{action}:{id}`.
fn ticket_of_button(call: &ComponentCall) -> &str {
    call.custom_id.split(':').nth(2).unwrap_or_default()
}

/// The ticket at the end of `modal:ticket:{action}:{id}`.
fn ticket_of_form(call: &FormCall) -> &str {
    call.custom_id.split(':').nth(3).unwrap_or_default()
}

/// The ticket of the button, for who handles it; the others are told the text `refused`.
async fn for_staff(call: &ComponentCall, refused: &str) -> Result<Option<TicketHere>, Failed> {
    let here = TicketHere::named(call, ticket_of_button(call), UNKNOWN_TO_BUTTON).await?;
    let Some(here) = here else {
        return Ok(None);
    };
    if !here.is_staff(call) {
        tell_text(call, refused).await?;
        return Ok(None);
    }
    Ok(Some(here))
}

/// Tells only who pressed a button whose message was kept as it is: an answer would be
/// written over it.
async fn tell_aside(call: &Call, told: String) -> Result<(), Failed> {
    call.follow_up_privately(&Message::text(told)).await?;
    Ok(())
}
