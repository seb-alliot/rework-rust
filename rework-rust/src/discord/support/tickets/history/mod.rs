//! « My old tickets »: what a member finds of the tickets they opened, once closed.
// Bot: ticketService.ts, `handleTicketHistoryAction` and what is around it.
mod actions;
mod details;
mod erasing;
mod list;

pub use actions::{ask_to_erase, erase, restore};
pub use details::show;
pub use list::{back, open};

use runique::{prelude::*, translation::Lang};

use super::{answers::tell_text, ticket_here::TicketHere};
use base_database::data_server::data_server_of;
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use entities_support::ticket::{Entity, Model, TicketStatus};

/// The states a ticket is found in there.
const CLOSED: [TicketStatus; 2] = [TicketStatus::Closed, TicketStatus::Archived];

fn is_closed(ticket: &Model) -> bool {
    CLOSED.contains(&ticket.status)
}

/// The ticket `ticket_id` among those of the server `guild_id`, one of its network included,
/// with the settings it was opened under.
// Bot: the list showed those of the whole network, and their buttons were refused.
async fn found(db: &ADb, guild_id: &str, ticket_id: &str) -> Result<Option<TicketHere>, DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let ticket = search!(Entity => Id eq ticket_id, GuildId eq data_id)
        .first(db)
        .await?;
    match ticket {
        Some(mut ticket) => {
            // An old row doesn't say where it was opened.
            let opened_on = ticket.origin_guild_id.get_or_insert_default();
            if opened_on.is_empty() {
                guild_id.clone_into(opened_on);
            }
            TicketHere::seen_from(db, guild_id, ticket).await
        }
        None => Ok(None),
    }
}

/// The ticket at the end of `ticket:{action}:{id}`, for who opened it.
async fn own_ticket(call: &ComponentCall) -> Result<Option<TicketHere>, Failed> {
    let ticket_id = call.custom_id.split(':').nth(2).unwrap_or_default();
    let here = match call.guild_id.as_deref() {
        Some(guild_id) => found(&call.engine.db, guild_id, ticket_id).await?,
        None => None,
    };
    let Some(here) = here else {
        tell_text(call, "y3_ticket_not_found_db").await?;
        return Ok(None);
    };
    if !here.is_opener(call) {
        tell_text(call, "y3_ticket_not_yours").await?;
        return Ok(None);
    }
    Ok(Some(here))
}

/// « Archived » or « Closed », before the type of the ticket, cut to `longest`.
fn heading(ticket: &Model, lang: Lang) -> (String, &str) {
    let badge = if ticket.status == TicketStatus::Archived {
        "y3_ticket_badge_archived"
    } else {
        "y3_ticket_badge_closed"
    };
    let label = ticket.ticket_type_label.as_deref();
    let label = label.filter(|label| !label.is_empty());
    (said(lang, badge), label.unwrap_or("Ticket"))
}
