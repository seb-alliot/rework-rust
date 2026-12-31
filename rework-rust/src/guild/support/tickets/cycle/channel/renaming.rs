//! Another name for the channel of a ticket. Nothing changes in the database: the name is
//! the channel's.
// Bot: ticketService.ts, `renameTicketChannel`.
use runique::{prelude::*, translation::Lang};

use crate::{
    cycle::{
        Actor, NotDone, channel::ticket_channel::cut, finding::home_of, said, said_with, success,
    },
    records::journal::{self, Event},
};
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Message},
    server_content::channels::{self, Found},
};
use entities_support::ticket::Model;

/// Gives the name the channel took, made of what was `asked`; `None` when the ticket has no
/// plain channel.
pub async fn rename(
    engine: &AEngine,
    ticket: &Model,
    actor: &Actor<'_>,
    asked: &str,
) -> Result<Option<String>, NotDone> {
    let lang = journal::spoken(engine, home_of(ticket)).await;
    let channel = match &ticket.channel_id {
        Some(channel_id) => channels::read(channel_id).await?,
        None => None,
    };
    let Some(channel) = channel.filter(Found::is_text) else {
        return Ok(None);
    };
    let fallback = if ticket.username.is_empty() {
        &ticket.user_id
    } else {
        &ticket.username
    };
    let name = of_ticket(asked, fallback);

    // Taken before the renaming: Discord allows two in ten minutes for each
    // channel, and the wait must not date the journal.
    let renamed_at = now();
    let by = [("user", actor.username)];
    let reason = said_with(&lang, "y3_ticket_rename_reason", &by);
    channels::rename(&channel.id, &name, &reason).await?;

    let renamed = Event::Renamed(&name, renamed_at);
    journal::tell_ticket_event(engine, ticket, actor, renamed).await;
    let done = renamed_message(&lang, &name, actor.id).await;
    if let Err(error) = messages::post(&channel.id, &done).await {
        tracing::warn!(%error, "renommage non annoncé dans le ticket");
    }
    Ok(Some(name))
}

/// What the bot says in the ticket once renamed.
async fn renamed_message(lang: &Lang, name: &str, actor_id: &str) -> Message {
    let about = [("name", name), ("id", actor_id)];
    let description = said_with(lang, "y3_ticket_renamed_desc", &about);
    let title = said(lang, "y3_ticket_renamed_title");
    Message::embed(success(title, description).await)
}

/// Lower-case letters, digits and single dashes: what is left of `text` for a
/// channel's name.
// Bot: ticketService.ts, `sanitizeTicketChannelName`.
fn cleaned(text: &str) -> String {
    let mut name = String::new();
    for letter in text.trim().to_lowercase().chars() {
        let letter = if letter.is_whitespace() || letter == '_' {
            '-'
        } else {
            letter
        };
        let kept = letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-';
        if kept && !(letter == '-' && name.ends_with('-')) {
            name.push(letter);
        }
    }
    cut(name.trim_matches('-').to_string())
}

/// The name of a ticket's channel for what was `asked`, `fallback` when
/// nothing of it can be kept.
// Bot: ticketService.ts, `buildTicketChannelName`.
fn of_ticket(asked: &str, fallback: &str) -> String {
    let mut base = cleaned(asked);
    if base.is_empty() {
        base = cleaned(fallback);
    }
    if base.is_empty() {
        base = "ticket".to_string();
    }
    if base.starts_with("ticket-") {
        base
    } else {
        cut(format!("ticket-{base}"))
    }
}
