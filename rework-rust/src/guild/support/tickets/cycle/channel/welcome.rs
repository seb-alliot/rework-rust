//! The first message of a ticket, written again as the ticket goes on.
use runique::{
    prelude::{
        serde_json::{Value, json},
        tracing,
    },
    translation::Lang,
};

use crate::{
    cycle::{
        Actor, channel::ticket_channel::messages_of_bot, said_with,
        staff_work::buttons::staff_buttons,
    },
    records::journal::{self, message_footer},
};
use base_discord::requests::messages::{self, Posted, components::Component};
use base_writing::sent_values::cut_text;
use entities_support::ticket::Model;

/// The flag of a message made of containers.
pub(in crate::cycle) const IS_CONTAINERS: u64 = 1 << 15;

const ROW: u64 = 1;
const BUTTON: u64 = 2;
const TEXT: u64 = 10;
const CONTAINER: u64 = 17;

/// A description alone may fill the 4000 characters Discord allows for the whole message.
const LONGEST_BODY: usize = 3800;

/// Whether `message` is the first one of the ticket, which its foot tells.
// Bot: ticketService.ts, `findTicketWelcomeMessage`.
fn is_welcome(message: &Posted, ticket_id: &str) -> bool {
    let mark = format!("Ticket ID: {ticket_id}");
    let is_marked = |part: &Value| {
        part["type"] == TEXT
            && part["content"]
                .as_str()
                .is_some_and(|text| text.contains(&mark))
    };
    message.components.iter().any(|part| {
        is_marked(part)
            || part["type"] == CONTAINER
                && part["components"]
                    .as_array()
                    .is_some_and(|parts| parts.iter().any(is_marked))
    })
}

/// Writes on the first message of the ticket what became of it: `body` is a text of
/// the bot, `rows` makes the buttons from those it had.
async fn rewrite_welcome(
    channel_id: &str,
    ticket: &Model,
    lang: &Lang,
    by: &Actor<'_>,
    (body, color): (&str, u32),
    rows: impl FnOnce(Vec<Value>) -> Vec<Value>,
) {
    let posted = messages_of_bot(channel_id, 100).await;
    let mut posted = posted.into_iter();
    let Some(welcome) = posted.find(|message| is_welcome(message, &ticket.id)) else {
        return;
    };
    let body = said_with(
        lang,
        body,
        &[
            ("id", by.id),
            ("author", &ticket.user_id),
            ("reason", &ticket.reason),
            ("description", &ticket.description),
        ],
    );
    let label = ticket.ticket_type_label.as_deref();
    let label = label.filter(|label| !label.is_empty()).unwrap_or("Ticket");
    let container = Component::container(
        Some(color),
        vec![
            Component::text(said_with(
                lang,
                "y3_ticket_status_title",
                &[("type", label)],
            )),
            Component::text(cut_text(&body, LONGEST_BODY)),
            Component::separator(false),
            Component::text(format!("-# {}", message_footer(&ticket.id))),
        ],
    );
    let mut parts = vec![json!(container)];
    parts.extend(rows(welcome.components));
    let message = json!({
        "components": parts,
        "flags": IS_CONTAINERS,
        "allowed_mentions": { "parse": [], "users": distinct(by.id, &ticket.user_id) },
    });
    if let Err(refusal) = messages::edit_written(channel_id, &welcome.id, message).await {
        tracing::warn!(why = refusal.in_full(), "accueil du ticket non mis à jour");
    }
}

/// The first message of a closed ticket: its buttons no longer answer.
pub(in crate::cycle) async fn close_welcome(
    channel_id: &str,
    ticket: &Model,
    lang: &Lang,
    by: &Actor<'_>,
) {
    let said = ("y3_ticket_body_closed", journal::DANGER);
    rewrite_welcome(channel_id, ticket, lang, by, said, disabled_rows).await;
}

/// The first message of a ticket just taken.
pub(in crate::cycle) async fn claim_welcome(
    channel_id: &str,
    ticket: &Model,
    lang: &Lang,
    by: &Actor<'_>,
    can_be_taken_over: bool,
) {
    let said = ("y3_ticket_body_claimed", journal::WARNING);
    let claim = can_be_taken_over.then_some("overclaim");
    let buttons = json!(staff_buttons(&ticket.id, lang, claim));
    rewrite_welcome(channel_id, ticket, lang, by, said, |_| vec![buttons]).await;
}

/// The first message of a ticket opened again: its buttons answer again.
pub async fn open_welcome(channel_id: &str, ticket: &Model, lang: &Lang, by: &Actor<'_>) {
    let said = ("y3_ticket_body_reopened", journal::PRIMARY);
    let buttons = json!(staff_buttons(&ticket.id, lang, Some("claim")));
    rewrite_welcome(channel_id, ticket, lang, by, said, |_| vec![buttons]).await;
}

/// The rows of buttons among `parts`, off.
fn disabled_rows(parts: Vec<Value>) -> Vec<Value> {
    let rows = parts.into_iter().filter(|part| part["type"] == ROW);
    let rows = rows.filter_map(|mut row| {
        let buttons = row["components"].as_array_mut()?;
        buttons.retain(|part| part["type"] == BUTTON);
        for button in buttons.iter_mut() {
            button["disabled"] = json!(true);
        }
        let is_kept = !buttons.is_empty();
        is_kept.then_some(row)
    });
    rows.collect()
}

/// Discord refuses a member named twice.
fn distinct<'a>(one: &'a str, other: &'a str) -> Vec<&'a str> {
    if one == other {
        vec![one]
    } else {
        vec![one, other]
    }
}
