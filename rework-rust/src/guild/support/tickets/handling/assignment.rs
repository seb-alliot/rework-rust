//! `POST /tickets/{ticket_id}/assign`: gives a ticket to one of the staff, or puts it
//! back in the queue.
// Bot: modules/ticketHelpdesk.ts.
use runique::{
    prelude::{serde_json::json, *},
    translation::Lang,
};

use super::{
    one_ticket::{ShownTicket, TicketInPath, not_done},
    ticket_steps::ticket_to_change,
};
use crate::{
    cycle::{
        NotDone,
        channel::{notices, ticket_channel},
        finding::home_of,
        replaced, step, success,
    },
    records::journal,
    setup::settings::TicketSettings,
};
use base_bot::told::{
    business_events::{BusinessEvent, announce},
    live_updates::{self, tell_pages},
};
use base_database::server_part::ServerPart;
use base_discord::{
    requests::messages::Message,
    server_content::{channels::Found, server},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use entities_support::ticket::{ActiveModel, Model, TicketStatus};
use guild_core::{
    access::{InGuild, Own},
    journal::note_by_hand,
};

const FAILED: &str = "api.ticket_assign_failed";

/// `POST /tickets/{ticket_id}/assign`, with the `userId` of who gets it, none for
/// nobody.
pub async fn assign(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let ticket = ticket_to_change(&engine, &member, ticket_id).await?;
    let refused = |key: &str| Failure::wrong(key);
    if !matches!(ticket.status, TicketStatus::Open | TicketStatus::Claimed) {
        return Err(refused("api.ticket_assign_needs_open"));
    }
    let ticket = match sent["userId"].as_str().filter(|id| is_discord_id(id)) {
        None => back_in_queue(&engine, &member, ticket).await?,
        Some(user_id) => {
            let found = server::member(&member.guild_id, user_id).await;
            let found = found.map_err(|error| not_done(NotDone::from(error), FAILED))?;
            let Some(chosen) = &*found else {
                return Err(refused("api.ticket_assign_not_member"));
            };
            let chosen = (chosen.id(), chosen.user.username.as_str());
            give(&engine, &member, ticket, chosen).await?
        }
    };
    forget_server_at_once(&engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::TICKETS);
    Ok(Json(json!({ "ticket": ShownTicket::from(&ticket) })).into_response())
}

async fn back_in_queue(
    engine: &AEngine,
    member: &InGuild,
    ticket: Model,
) -> Result<Model, Failure> {
    let mut free: ActiveModel = ticket.into();
    free.status = Set(TicketStatus::Open);
    free.claimed_by_id = Set(None);
    free.claimed_by_name = Set(None);
    let ticket = free.update(&engine.db).await?;
    let session = &member.session;
    let unclaimed = BusinessEvent::TicketUnclaimed(step(&ticket, &session.user_id));
    announce(&ticket.guild_id, &unclaimed);

    if let Some(channel) = channel_of(&ticket).await {
        let lang = journal::spoken(engine, home_of(&ticket)).await;
        let title = in_server(&lang, "ticket_unassigned_title", &[]);
        let by = [("by", session.username.as_str())];
        let description = in_server(&lang, "ticket_unassigned_text", &by);
        let told = Message::embed(success(title, description).await);
        ticket_channel::post(&channel.id, &told).await;
    }
    Ok(ticket)
}

/// Gives the ticket to `chosen`, their identifier and their name; the writing opens
/// there if it waited for someone to take it.
async fn give(
    engine: &AEngine,
    member: &InGuild,
    ticket: Model,
    (user_id, name): (&str, &str),
) -> Result<Model, Failure> {
    let db = &engine.db;
    let was_locked = ticket.lock_until_claim;
    let mut given: ActiveModel = ticket.into();
    given.status = Set(TicketStatus::Claimed);
    given.claimed_by_id = Set(Some(user_id.to_string()));
    given.claimed_by_name = Set(Some(name.to_string()));
    given.lock_until_claim = Set(false);
    let ticket = given.update(db).await?;
    let session = &member.session;
    let claimed = BusinessEvent::TicketClaimed(step(&ticket, &session.user_id));
    announce(&ticket.guild_id, &claimed);

    let lang = journal::spoken(engine, home_of(&ticket)).await;
    if was_locked && let Some(settings) = TicketSettings::of_server(db, home_of(&ticket)).await? {
        ticket_channel::set_writing(&ticket, &settings, &lang, false).await;
    }
    if let Some(channel) = channel_of(&ticket).await {
        let title = in_server(&lang, "ticket_assigned_title", &[]);
        let values = [("id", user_id), ("by", session.username.as_str())];
        let description = in_server(&lang, "ticket_assigned_text", &values);
        let told = success(title, description).await;
        notices::announce_claim(&channel.id, told, Some(user_id)).await;
    }
    let details = format!("Ticket de {} attribué à {name}.", ticket.username);
    note_by_hand(db, member, "Tickets", "Ticket attribué", &details).await;
    Ok(ticket)
}

/// The channel of the ticket, or its thread, when it takes messages.
async fn channel_of(ticket: &Model) -> Option<Found> {
    let channel = ticket_channel::read(ticket_channel::place_of(ticket)?).await?;
    (channel.is_text() || channel.is_thread()).then_some(channel)
}

/// The text of the dashboard under `key`, in the language of the server.
fn in_server(lang: &Lang, key: &str, values: &[(&str, &str)]) -> String {
    replaced(&lang.get(&format!("api.{key}")), values)
}
