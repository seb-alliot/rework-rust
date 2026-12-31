//! `/ticket close`, and `/ticket close-request`, which asks its member first.
use super::told_of;
use crate::{
    answers::tell_text,
    handling::actor,
    outside::{begin, tell_why},
    ticket_here::TicketHere,
};
use discord_shared::{checks::failures::Failed, sending::calls::CommandCall};
use entities_support::ticket::TicketStatus;
use guild_tickets::cycle::ending::{close_requests, closing};

const ALREADY_CLOSED: &str = "c7_ticket_close_err_already_closed";

pub async fn close(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !here.is_opener(call) && !here.is_staff(call) {
        return tell_text(call, "c7_ticket_close_err_no_permission").await;
    }
    if here.ticket.status == TicketStatus::Closed {
        return tell_text(call, ALREADY_CLOSED).await;
    }
    // Bot: answered once closed, more often than not after the three seconds of Discord.
    call.answer_later_privately().await?;
    let closed = closing::close(&call.engine, &here.ticket.id, &actor(call)).await?;
    let told = if closed.is_some() {
        "c7_ticket_close_success"
    } else {
        ALREADY_CLOSED
    };
    tell_text(call, told).await
}

pub async fn ask_to_close(call: &CommandCall, here: &TicketHere) -> Result<(), Failed> {
    if !begin(call, here).await? {
        return Ok(());
    }
    let hours = call.integer("delai");
    let hours = hours.and_then(|hours| i32::try_from(hours).ok());
    let (ticket, actor) = (&here.ticket, actor(call));
    match close_requests::ask(&call.engine, ticket, &actor, call.text("raison"), hours).await {
        Ok(()) => tell_text(call, "c7_ticket_closerequest_success").await,
        Err(why) => tell_why(call, told_of(why)).await,
    }
}
