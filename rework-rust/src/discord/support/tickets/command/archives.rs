//! `/ticket archive` and `/ticket unarchive`.
use super::told_of;
use crate::{
    answers::tell_text,
    handling::actor,
    outside::{begin, tell_why},
    ticket_here::TicketHere,
};
use discord_shared::{checks::failures::Failed, sending::calls::CommandCall};
use guild_tickets::{
    cycle::ending::archiving,
    records::journal::{self, Event},
};

pub async fn archive(call: &CommandCall, here: TicketHere) -> Result<(), Failed> {
    if !begin(call, &here).await? {
        return Ok(());
    }
    // It tells the journal itself.
    match archiving::archive(&call.engine, here.ticket, &actor(call)).await {
        Ok(_) => tell_text(call, "c7_ticket_archive_success").await,
        Err(why) => tell_why(call, told_of(why)).await,
    }
}

pub async fn unarchive(call: &CommandCall, here: TicketHere) -> Result<(), Failed> {
    if !begin(call, &here).await? {
        return Ok(());
    }
    let actor = actor(call);
    match archiving::unarchive(&call.engine, here.ticket, &actor).await {
        Ok(ticket) => {
            journal::tell_ticket_event(&call.engine, &ticket, &actor, Event::Unarchived).await;
            tell_text(call, "c7_ticket_unarchive_success").await
        }
        Err(why) => tell_why(call, told_of(why)).await,
    }
}
