//! « Close », under a ticket: for the staff, and for who opened it.
// Bot: ticketService.ts, `handleTicketButton`, action `close`.
use super::{actor, ticket_of_button};
use crate::{
    answers::{UNKNOWN_TO_BUTTON, tell_text},
    ticket_here::TicketHere,
};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use entities_support::ticket::TicketStatus;
use guild_tickets::cycle::ending::closing;

pub async fn close(call: &ComponentCall) -> Result<(), Failed> {
    let here = TicketHere::named(call, ticket_of_button(call), UNKNOWN_TO_BUTTON).await?;
    let Some(here) = here else {
        return Ok(());
    };
    if !here.is_opener(call) && !here.is_staff(call) {
        return tell_text(call, "y3_ticket_close_no_permission").await;
    }
    if here.ticket.status == TicketStatus::Closed {
        return tell_text(call, "y3_ticket_already_closed").await;
    }
    call.update_later().await?;
    closing::close(&call.engine, &here.ticket.id, &actor(call)).await?;
    Ok(())
}
