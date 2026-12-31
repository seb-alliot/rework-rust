//! The case of the member who opened the ticket.
// Bot: ticketService.ts, `handleTicketButton`, action `info`.
use runique::prelude::tracing;

use super::for_staff;
use crate::answers::tell_text;
use discord_sanctions::case::panel::Asked;
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_tickets::cycle::finding::home_of;

pub async fn show(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, "y3_ticket_no_permission").await? else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let ticket = &here.ticket;
    match Asked::summary(home_of(ticket), &ticket.user_id)
        .drawn(call)
        .await
    {
        Ok(panel) => call.edit_answer(&panel).await,
        Err(error) => {
            tracing::error!(%error, "casier du membre non dessiné pour le ticket");
            tell_text(call, "y3_ticket_profile_failed").await
        }
    }
}
