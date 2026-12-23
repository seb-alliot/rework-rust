//! `PATCH /tickets/{ticket_id}/properties`: how urgent a ticket is, and the tags
//! the staff sorts it by.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{
    enter,
    one_ticket::{TicketInPath, found},
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{format::strings_in, request::JsonBody, response::Failure, sent_values::cut},
    entities::ticket,
    guild::{access::InGuild, journal},
    routes::bot_rust::live_updates::{self, tell_pages},
};

/// Each priority, and its name in the journal.
const PRIORITIES: [(&str, &str); 4] = [
    ("LOW", "basse"),
    ("NORMAL", "normale"),
    ("HIGH", "haute"),
    ("URGENT", "urgente"),
];
const MOST_TAGS: usize = 10;
const LONGEST_TAG: usize = 30;

/// The tags in lower case, each one once, with dashes for spaces.
fn tags_in(sent: &Value) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in strings_in(sent) {
        let words: Vec<&str> = tag.split_whitespace().collect();
        let tag = words.join("-").to_lowercase();
        let tag = cut(&tag, LONGEST_TAG);
        if !tag.is_empty() && tags.iter().all(|known| known != tag) {
            tags.push(tag.to_string());
        }
        if tags.len() == MOST_TAGS {
            break;
        }
    }
    tags
}

/// `PATCH /tickets/{ticket_id}/properties`: `{ priority?, tags? }`. For
/// administrators.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let before = found(db, &data_id, ticket_id).await?;

    let mut changes = ticket::ActiveModel {
        id: Set(before.id),
        ..Default::default()
    };
    let mut told = Vec::new();
    if let Some(sent) = sent.get("priority") {
        let known = PRIORITIES.iter().find(|(priority, _)| sent == priority);
        let Some((priority, name)) = known else {
            let why = t("api.ticket_priority_unknown");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        };
        if before.priority != *priority {
            told.push(format!("priorité {name}"));
        }
        changes.priority = Set((*priority).to_string());
    }
    if let Some(sent) = sent.get("tags") {
        let tags = tags_in(sent);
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
        journal::note(db, &member, entry).await;
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    Ok(Json(json!({ "ticket": {
        "id": ticket.id,
        "priority": ticket.priority,
        "tags": ticket.tags.unwrap_or_default(),
    } }))
    .into_response())
}
