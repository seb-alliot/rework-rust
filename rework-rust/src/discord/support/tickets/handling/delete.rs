//! « Delete », under a closed ticket: its transcript stays, its channel goes.
// Bot: ticketService.ts, `handleTicketButton`, action `delete`.
use std::time::Duration;

use runique::{prelude::tracing, translation::Lang};

use super::{actor, for_staff, tell_aside};
use crate::answers::{tell, tell_text};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_support::ticket::Model;
use guild_tickets::cycle::{
    channel::ticket_channel::place_of,
    ending::deleting::{Leaving, remove_channel},
    staff_work::buttons::is_kept,
};

pub async fn delete(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, "y3_ticket_delete_staff_only").await? else {
        return Ok(());
    };
    let ticket = here.ticket;
    // An old message may still have the button from before the lock.
    if is_kept(&ticket) {
        return tell(call, lock_message(&ticket, call.lang)).await;
    }
    let Some(channel_id) = place_of(&ticket).map(str::to_string) else {
        return tell_text(call, "y3_ticket_deleted_title").await;
    };
    let told = said(call.lang, "y3_ticket_transcribing");
    call.answer(&Message::text(told)).await?;
    let leaving = Leaving {
        wait: Duration::from_secs(3),
        says_goodbye: false,
    };
    let removed = remove_channel(&call.engine, ticket, &channel_id, &actor(call), leaving).await;
    if let Err(why) = removed {
        tracing::error!(%why, "ticket non supprimé");
        return tell_aside(call, said(call.lang, "y3_ticket_transcribe_failed")).await;
    }
    Ok(())
}

/// Who keeps the ticket from deletion, until when and why.
// Bot: ticketLifecycleService.ts, `deletionLockMessage`.
pub fn lock_message(ticket: &Model, lang: Lang) -> String {
    let name = |name: &str| format!("y5_ticketLifecycleService_lock_{name}");
    let holder = ticket.deletion_locked_by_id.as_deref();
    let holder = holder.filter(|id| !id.is_empty());
    let holder_name = ticket.deletion_locked_by_name.clone();
    let holder_name = holder_name.filter(|name| !name.is_empty());
    let holder = holder.map(|id| format!("<@{id}>"));
    let holder = holder.or(holder_name);
    let holder = holder.unwrap_or_else(|| said(lang, &name("staff")));
    let until = match ticket.deletion_locked_until {
        Some(until) => {
            let until = until.and_utc().timestamp().to_string();
            said_with(lang, &name("until"), &[("ts", &until)])
        }
        None => said(lang, &name("forever")),
    };
    let reason = ticket.deletion_lock_reason.as_deref();
    let reason = reason.filter(|reason| !reason.is_empty());
    let reason = reason.map_or_else(String::new, |reason| {
        said_with(lang, &name("reason"), &[("reason", reason)])
    });
    let values = [
        ("holder", holder.as_str()),
        ("until", &until),
        ("reason", &reason),
    ];
    said_with(lang, &name("message"), &values)
}
