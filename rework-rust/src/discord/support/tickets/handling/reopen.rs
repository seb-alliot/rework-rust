//! « Open again », under a closed ticket.
// Bot: ticketService.ts, `handleTicketButton`, action `reopen`.
use runique::prelude::tracing;

use super::{actor, for_staff, tell_aside};
use base_discord::requests::messages::{Mentions, Message};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_support::ticket::TicketStatus;
use guild_tickets::{
    cycle::{
        NotDone,
        channel::{ticket_channel, welcome},
        ending::reopening::open_again,
        finding::home_of,
        success,
    },
    records::journal::{self, Event},
};

pub async fn reopen(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, "y3_ticket_reopen_staff_only").await? else {
        return Ok(());
    };
    call.update_later().await?;
    let (actor, engine) = (actor(call), &call.engine);
    let was_archived = here.ticket.status == TicketStatus::Archived;
    let (ticket, place) = match open_again(engine, here.ticket, &actor).await {
        Ok(opened) => opened,
        Err(NotDone::Refused(why)) => return tell_aside(call, why).await,
        Err(NotDone::Failed(why)) => {
            tracing::error!(why, "ticket non réouvert");
            return Err(Failed::Undelivered("ticket non réouvert"));
        }
    };

    let lang = journal::spoken(engine, home_of(&ticket)).await;
    let log_channel = here.settings.ticket_log_channel_id.as_deref();
    if was_archived {
        journal::tell(log_channel, &lang, &ticket, &actor, Event::Unarchived).await;
    }
    if let Some(place) = place {
        welcome::open_welcome(&place.id, &ticket, &lang, &actor).await;
        let title = said(lang, "y3_ticket_reopened_title");
        let told = said_with(lang, "y3_ticket_staff_reopened_desc", &[("id", actor.id)]);
        let mut users = vec![actor.id.to_string()];
        if ticket.user_id != actor.id {
            users.push(ticket.user_id.clone());
        }
        let told = Message::embed(success(title, told).await).notifying(Mentions::Only {
            users,
            roles: Vec::new(),
        });
        ticket_channel::post(&place.id, &told).await;
    }
    journal::tell(log_channel, &lang, &ticket, &actor, Event::Reopened).await;
    Ok(())
}
