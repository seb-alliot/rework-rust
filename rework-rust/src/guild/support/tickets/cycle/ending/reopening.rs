//! Opening a closed ticket again, in the channel it kept.
// Bot: ticketActionsService.ts, `reopenTicket`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
};

use crate::{
    cycle::{
        Actor, NotDone, channel::ticket_channel, ending::archiving, finding::home_of,
        forget_archives, said, said_with, single_change::change, success,
    },
    records::journal::{self, Event},
    setup::settings::TicketSettings,
};
use base_database::{db::now, server_part::ServerPart};
use base_discord::{
    requests::{changes::Target, messages::Message},
    rights::permissions::{READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::channels::Found,
};
use entities_support::ticket::{ActiveModel, Model, TicketStatus};

/// Opens the ticket again. One whose channel was deleted is restored from its
/// transcript instead (`restoring`).
pub async fn reopen(engine: &AEngine, ticket: Model, actor: &Actor<'_>) -> Result<Model, NotDone> {
    let (ticket, place) = open_again(engine, ticket, actor).await?;
    if let Some(channel) = place.filter(Found::is_text) {
        let lang = journal::spoken(engine, home_of(&ticket)).await;
        let title = said(&lang, "tka_reopen_title");
        let notice = said_with(&lang, "tka_reopen_notice", &[("name", actor.username)]);
        let message = Message::embed(success(title, notice).await);
        ticket_channel::post(&channel.id, &message).await;
    }
    journal::tell_ticket_event(engine, &ticket, actor, Event::Reopened).await;
    Ok(ticket)
}

/// Opens the ticket again without a word: who calls tells it in the channel or the thread,
/// given back too, then in the journal ([`Event::Reopened`]).
pub async fn open_again(
    engine: &AEngine,
    ticket: Model,
    actor: &Actor<'_>,
) -> Result<(Model, Option<Found>), NotDone> {
    let lang = journal::spoken(engine, home_of(&ticket)).await;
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
    let mut open = ActiveModel {
        status: Set(TicketStatus::Open),
        closed_by_id: Set(None),
        closed_by_name: Set(None),
        closed_at: Set(None),
        closed_spans: Set(closed_spans),
        ..<ActiveModel as Default>::default()
    };
    forget_archives(&mut open);
    let Some(ticket) = change(&engine.db, &ticket, open).await? else {
        return refused("tka_err_not_closed");
    };

    let place = match ticket_channel::place_of(&ticket) {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    if let Some(place) = &place {
        give_back(engine, &ticket, place, &lang).await?;
    }
    Ok((ticket, place))
}

/// Gives its place back to who opened the ticket. One closed before anyone took it still
/// waits for someone: it opens again without the writing.
// Bot: `reopenTicket` allowed the writing whatever the lock, unlike the button.
async fn give_back(
    engine: &AEngine,
    ticket: &Model,
    place: &Found,
    lang: &Lang,
) -> Result<(), DbErr> {
    if place.is_text() {
        let reads = VIEW_CHANNEL | READ_MESSAGE_HISTORY;
        let (allow, deny) = if ticket.lock_until_claim {
            (reads, SEND_MESSAGES)
        } else {
            (reads | SEND_MESSAGES, 0)
        };
        let opener = Target::Member(&ticket.user_id);
        ticket_channel::set_rule(place, opener, allow, deny).await;
        ticket_channel::rename_by_state(place, lang, true);
    }
    if !ticket.lock_until_claim {
        ticket_channel::close_thread(ticket, place, lang, false).await;
    } else if let Some(settings) = TicketSettings::of_server(&engine.db, home_of(ticket)).await? {
        ticket_channel::set_writing(ticket, &settings, lang, true).await;
    }
    Ok(())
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
