//! `/ticket delete`: its transcript stays, its channel goes.
// Bot: ticket.ts, `execute`. It told neither the journal nor the automations.
use std::time::Duration;

use super::told_of;
use crate::{
    answers::{tell, tell_text},
    handling::{actor, delete::lock_message},
    ticket_here::TicketHere,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};
use guild_tickets::cycle::{
    ending::{
        deleting::{Leaving, remove_channel},
        transcript_writing::address_of,
    },
    staff_work::buttons::is_kept,
};

pub async fn delete(call: &CommandCall, here: TicketHere) -> Result<(), Failed> {
    if !here.is_staff(call) {
        return tell_text(call, "c7_ticket_delete_err_staff_only").await;
    }
    let ticket = here.ticket;
    if is_kept(&ticket) {
        return tell(call, lock_message(&ticket, call.lang)).await;
    }
    call.answer_later_privately().await?;
    let channel_id = ticket.channel_id.clone().unwrap_or_default();
    let leaving = Leaving {
        wait: Duration::from_secs(3),
        says_goodbye: true,
    };
    let removed = remove_channel(&call.engine, ticket, &channel_id, &actor(call), leaving).await;
    let (told, name, value) = match removed {
        Ok(Some(transcript_id)) => {
            let address = address_of(&transcript_id);
            ("c7_ticket_delete_success", "link", address)
        }
        // Someone else is deleting it.
        Ok(None) => return tell_text(call, "y3_ticket_deleted_title").await,
        Err(why) => {
            let why = told_of(why);
            let why = why.unwrap_or_else(|| said(call.lang, "c7_ticket_unknown_error"));
            ("c7_ticket_delete_err_failed", "error", why)
        }
    };
    tell(call, said_with(call.lang, told, &[(name, &value)])).await
}
