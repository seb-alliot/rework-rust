//! `/ticket reopen`.
// Bot: ticket.ts, `execute`. It told neither the journal nor the automations, and left the
// first message with its buttons off.
use super::told_of;
use crate::{answers::tell_text, handling::actor, outside::tell_why, ticket_here::TicketHere};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};
use entities_support::ticket::TicketStatus;
use guild_tickets::{
    cycle::{
        channel::{ticket_channel, welcome},
        ending::reopening::open_again,
        finding::home_of,
        success,
    },
    records::journal::{self, Event},
};

pub async fn reopen(call: &CommandCall, here: TicketHere) -> Result<(), Failed> {
    if !here.is_staff(call) {
        return tell_text(call, "c7_ticket_reopen_err_staff_only").await;
    }
    // One in the archives leaves them first, by `/ticket unarchive`.
    if here.ticket.status != TicketStatus::Closed {
        return tell_text(call, "c7_ticket_reopen_err_not_closed").await;
    }
    call.answer_later_privately().await?;
    let (actor, engine) = (actor(call), &call.engine);
    let (ticket, place) = match open_again(engine, here.ticket, &actor).await {
        Ok(opened) => opened,
        Err(why) => return tell_why(call, told_of(why)).await,
    };
    let lang = journal::spoken(engine, home_of(&ticket)).await;
    if let Some(place) = place {
        welcome::open_welcome(&place.id, &ticket, &lang, &actor).await;
        let title = said(lang, "c7_ticket_reopen_embed_title");
        let told = said_with(lang, "c7_ticket_reopen_embed_desc", &[("userId", actor.id)]);
        let told = Message::embed(success(title, told).await);
        ticket_channel::post(&place.id, &told).await;
    }
    let log_channel = here.settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, &lang, &ticket, &actor, Event::Reopened).await;
    tell_text(call, "c7_ticket_reopen_success").await
}
