//! `PATCH /tickets/{ticket_id}/properties`: how urgent a ticket is, and the tags
//! the staff sorts it by.
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*, translation::t};

use super::one_ticket::{TicketInPath, find_ticket};
use crate::{
    enter_to_write,
    formulaires::{KnownPriority, Priority},
};
use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::strings_in, sent_values::cut_text};
use entities_support::ticket;
use form_shared::sent_columns::checked;
use guild_core::{
    access::{InGuild, Own},
    journal,
};

const MOST_TAGS: usize = 10;
const LONGEST_TAG: usize = 30;

/// The tags in lower case, each one once, with dashes for spaces.
fn tags_in(sent: &Value) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in strings_in(sent) {
        let words: Vec<&str> = tag.split_whitespace().collect();
        let tag = words.join("-").to_lowercase();
        let tag = cut_text(&tag, LONGEST_TAG);
        if !tag.is_empty() && tags.iter().all(|known| known != tag) {
            tags.push(tag.to_string());
        }
        if tags.len() == MOST_TAGS {
            break;
        }
    }
    tags
}

/// `PATCH /tickets/{ticket_id}/properties`: `{ priority?, tags? }`. For who may set
/// tickets up.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter_to_write(db, &member).await?;
    let before = find_ticket(db, &data_id, ticket_id).await?;
    let priority = match sent.get("priority") {
        Some(sent) => Some(known(sent.as_str().and_then(Priority::known))?),
        None => None,
    };
    let tags = sent.get("tags").map(tags_in);
    save_priority_and_tags(&engine, &member, before, priority, tags).await
}

/// Changes how urgent the ticket is, as `sent` from the page.
pub async fn change_priority_sent(
    engine: &AEngine,
    member: &InGuild,
    ticket_id: String,
    sent: Priority,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter_to_write(db, member).await?;
    let form = checked(sent, request).await?;
    let before = find_ticket(db, &data_id, ticket_id).await?;
    let priority = known(form.picked())?;
    save_priority_and_tags(engine, member, before, Some(priority), None).await
}

/// `priority`, or why it is refused when it isn't one.
fn known(priority: Option<&'static KnownPriority>) -> Result<&'static KnownPriority, Failure> {
    priority.ok_or_else(|| Failure::refused(StatusCode::BAD_REQUEST, &t(Priority::UNKNOWN)))
}

/// Writes what is given of `before`.
async fn save_priority_and_tags(
    engine: &AEngine,
    member: &InGuild,
    before: ticket::Model,
    priority: Option<&KnownPriority>,
    tags: Option<Vec<String>>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let mut changes = ticket::ActiveModel {
        id: Set(before.id),
        ..Default::default()
    };
    let mut told = Vec::new();
    if let Some(priority) = priority {
        if before.priority != priority.value {
            told.push(format!("priorité {}", priority.journal_name));
        }
        changes.priority = Set(priority.value.to_string());
    }
    if let Some(tags) = tags {
        if before.tags.unwrap_or_default() != tags {
            let written = match tags.as_slice() {
                [] => "aucune".to_string(),
                tags => tags.join(", "),
            };
            told.push(format!("étiquettes : {written}"));
        }
        changes.tags = Set(Some(tags));
    }
    let ticket = changes.update(db).await?;

    if !told.is_empty() {
        let details = format!("Ticket de {} : {}.", ticket.username, told.join(" ; "));
        let entry = journal::Entry {
            module: "Tickets",
            action: "Ticket modifié",
            details: &details,
            kind: "Manuel",
            channel_id: None,
        };
        journal::note(db, member, entry).await;
    }
    forget_server_at_once(engine, &member.guild_id).await;
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    Ok(Json(json!({ "ticket": {
        "id": ticket.id,
        "priority": ticket.priority,
        "tags": ticket.tags.unwrap_or_default(),
    } }))
    .into_response())
}
