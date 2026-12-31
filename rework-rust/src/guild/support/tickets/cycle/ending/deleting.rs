//! Deleting a ticket: its channel goes and its transcript stays; a ticket from the web
//! or a mail, which has neither, goes with its messages.
// Bot: modules/tickets.ts, `POST /tickets/:ticketId/delete`.
use std::time::Duration;

use runique::{prelude::*, sea_orm::Condition, translation::Lang};

use crate::{
    cycle::{
        Actor, NotDone,
        channel::ticket_channel,
        ending::{closing, transcript_writing},
        finding::home_of,
        said, said_with, settings_of,
        single_change::change_while,
        success,
    },
    records::journal::{self, Event},
    setup::settings::TicketSettings,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_discord::{
    requests::messages::Message,
    server_content::{channel_changes, channels, server},
};
use entities_support::ticket::{ActiveModel, Column, Model, TicketStatus};
use member_notifications::{
    kinds::TICKET_UPDATE,
    sending::{Notice, Severity, Ways, send_to_each},
};

/// How the channel goes, for who is still in it.
pub struct Leaving {
    /// Left to them before it does.
    pub wait: Duration,
    /// Whether they are given the address of the transcript there.
    pub says_goodbye: bool,
}

/// Deletes a ticket that has no channel. Who calls checked the right to.
pub async fn erase(engine: &AEngine, ticket: Model, actor: &Actor<'_>) -> Result<(), NotDone> {
    ticket.clone().delete(&engine.db).await?;
    journal::tell_ticket_event(engine, &ticket, actor, Event::Deleted(None)).await;
    Ok(())
}

/// Deletes the channel or the thread of the ticket, once written down; gives the identifier
/// of the transcript, `None` when Discord no longer had it, or when someone else is
/// deleting it. A ticket still open is closed first.
pub async fn remove_channel(
    engine: &AEngine,
    ticket: Model,
    channel_id: &str,
    actor: &Actor<'_>,
    leaving: Leaving,
) -> Result<Option<String>, NotDone> {
    let db = &engine.db;
    // An outage of Discord isn't a channel gone: the ticket would lose it for good.
    let channel = channels::read(channel_id).await?;
    let channel = channel.filter(|channel| channel.is_text() || channel.is_thread());
    let Some(channel) = channel else {
        let guild_id = ticket.guild_id.clone();
        let mut without: ActiveModel = ticket.into();
        without.channel_id = Set(None);
        without.update(db).await?;
        tell_pages(&guild_id, live_updates::TICKETS);
        return Ok(None);
    };

    let lang = journal::spoken(engine, home_of(&ticket)).await;
    let settings = settings_of(engine, home_of(&ticket), &lang, "y3_ticket_no_config").await?;
    let transcript_id = transcript_writing::write(db, &channel, &ticket, &settings).await?;
    let ticket = closed_before(engine, ticket, actor).await?;
    let mut gone = ActiveModel {
        channel_id: Set(None),
        status: Set(TicketStatus::Closed),
        transcript_id: Set(Some(transcript_id.clone())),
        ..<ActiveModel as Default>::default()
    };
    if channel.is_thread() {
        // Bot: it stayed on the ticket, which seemed to have a place still.
        gone.thread_id = Set(None);
    }
    let same_transcript = match ticket.transcript_id.as_deref() {
        Some(id) => Column::TranscriptId.eq(id),
        None => Column::TranscriptId.is_null(),
    };
    let still = Condition::all().add(same_transcript);
    let Some(ticket) = change_while(db, &ticket, still, gone).await? else {
        return Ok(None);
    };

    let address = transcript_writing::address_of(&transcript_id);
    if leaving.says_goodbye {
        let title = said(&lang, "c7_ticket_delete_embed_title");
        let link = [("link", address.as_str())];
        let goodbye = said_with(&lang, "c7_ticket_delete_embed_desc", &link);
        let goodbye = Message::embed(success(title, goodbye).await);
        ticket_channel::post(&channel.id, &goodbye).await;
    }
    let reason = said_with(
        &lang,
        "y3_ticket_delete_reason",
        &[("user", actor.username), ("id", &transcript_id)],
    );
    let channel_id = channel.id;
    tokio::spawn(async move {
        tokio::time::sleep(leaving.wait).await;
        let removed = channel_changes::remove(&channel_id, &reason).await;
        ticket_channel::log_failure(removed, "suppression du salon");
    });

    send_transcript(db, &ticket, &settings, actor, &address, &lang).await;
    let log_channel = settings.ticket_log_channel_id.as_deref();
    let deleted = Event::Deleted(Some(&address));
    journal::tell(log_channel, &lang, &ticket, actor, deleted).await;
    Ok(Some(transcript_id))
}

/// The ticket, closed by `actor` if nobody had closed it.
// Bot: the button and the dashboard only wrote `CLOSED`: without a date nor an author, untold
// to who listens to the tickets, and its member asked nothing.
async fn closed_before(engine: &AEngine, ticket: Model, actor: &Actor<'_>) -> Result<Model, DbErr> {
    if !matches!(ticket.status, TicketStatus::Open | TicketStatus::Claimed) {
        return Ok(ticket);
    }
    let Some(mut closed) = closing::close(engine, &ticket.id, actor).await? else {
        return Ok(ticket);
    };
    closed.origin_guild_id = ticket.origin_guild_id;
    Ok(closed)
}

/// Sends the address of the transcript to those the server chose: who opened the
/// ticket, the staff who had it.
// Bot: ticketTranscriptOptions.ts, `transcriptDmRecipients`.
async fn send_transcript(
    db: &ADb,
    ticket: &Model,
    settings: &TicketSettings,
    actor: &Actor<'_>,
    address: &str,
    lang: &Lang,
) {
    let mut told = Vec::new();
    if settings.ticket_transcript_dm_opener {
        told.push(ticket.user_id.as_str());
    }
    if settings.ticket_transcript_dm_staff {
        told.extend(ticket.claimed_by_id.as_deref());
        told.extend(ticket.closed_by_id.as_deref());
        told.push(actor.id);
    }
    told.retain(|id| !id.is_empty());
    if told.is_empty() {
        return;
    }
    let guild_id = home_of(ticket);
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let name = server.map_or(guild_id, |server| server.name.as_str());
    let title = said(lang, "y3_ticket_transcript_dm_title");
    let about = [
        ("reason", ticket.reason.as_str()),
        ("guild", name),
        ("url", address),
    ];
    let message = said_with(lang, "y3_ticket_transcript_dm_body", &about);
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &TICKET_UPDATE,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some(address),
        actor_id: None,
        data: None,
    };
    send_to_each(db, told, &notice, Ways::default).await;
}
