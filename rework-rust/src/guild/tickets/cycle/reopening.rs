//! Opening a closed ticket again, in the channel it kept.
// Bot: ticketActionsService.ts, `reopenTicket`.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{Actor, NotDone, archiving, forget_archives, said, said_with, success, ticket_channel};
use crate::records::journal::{self, Event};
use base_database::db::now;
use base_discord::{
    requests::{changes::Target, messages::Message},
    rights::permissions::{READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL},
};
use entities_support::ticket::{ActiveModel, Model, TicketStatus};

/// Opens the ticket again. One whose channel was deleted is restored from its
/// transcript instead (`restoring`).
pub async fn reopen(engine: &AEngine, ticket: Model, actor: &Actor<'_>) -> Result<Model, NotDone> {
    let lang = journal::spoken(engine, &ticket.guild_id).await;
    let refused = |key: &str| Err(NotDone::Refused(said(&lang, key)));
    if !matches!(ticket.status, TicketStatus::Closed | TicketStatus::Archived) {
        return refused("tka_err_not_closed");
    }
    if ticket.source == "DISCORD" && ticket_channel::place_of(&ticket).is_none() {
        return refused("tka_err_deleted");
    }

    // Out of the archives first: its channel would stay put away, and silent.
    let ticket = if ticket.status == TicketStatus::Archived {
        match archiving::unarchive(engine, ticket.clone(), actor).await {
            Ok(closed) => closed,
            Err(why) => {
                tracing::error!(%why, "ticket non désarchivé avant sa réouverture");
                ticket
            }
        }
    } else {
        ticket
    };

    let closed_spans = with_closed_span(&ticket);
    let mut open: ActiveModel = ticket.into();
    open.status = Set(TicketStatus::Open);
    open.closed_by_id = Set(None);
    open.closed_by_name = Set(None);
    open.closed_at = Set(None);
    open.closed_spans = Set(closed_spans);
    forget_archives(&mut open);
    let ticket = open.update(&engine.db).await?;

    let channel = match &ticket.channel_id {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    if let Some(channel) = channel.filter(|channel| channel.is_text()) {
        let granted = VIEW_CHANNEL | SEND_MESSAGES | READ_MESSAGE_HISTORY;
        let opener = Target::Member(&ticket.user_id);
        ticket_channel::set_rule(&channel, opener, granted, 0).await;
        ticket_channel::rename_by_state(&channel, &lang, true);
        let title = said(&lang, "tka_reopen_title");
        let notice = said_with(&lang, "tka_reopen_notice", &[("name", actor.username)]);
        let message = Message::embed(success(title, notice).await);
        ticket_channel::post(&channel.id, &message).await;
    }
    journal::tell_ticket_event(engine, &ticket.guild_id, &ticket, actor, Event::Reopened).await;
    Ok(ticket)
}

/// The closed periods of the ticket, the one that ends now added: its transcript
/// may leave them out.
// Bot: ticketTranscriptOptions.ts, `withClosedSpan`.
fn with_closed_span(ticket: &Model) -> Value {
    let is_span = |span: &&Value| span["from"].is_string() && span["to"].is_string();
    let kept = ticket.closed_spans.as_array().into_iter().flatten();
    let mut spans: Vec<Value> = kept.filter(is_span).cloned().collect();
    if let Some(closed_at) = ticket.closed_at {
        spans.push(json!({
            "from": journal::timestamp(closed_at),
            "to": journal::timestamp(now()),
        }));
    }
    Value::Array(spans)
}
