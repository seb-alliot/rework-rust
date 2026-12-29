//! Deleting a ticket: its channel goes and its transcript stays; a ticket from the web
//! or a mail, which has neither, goes with its messages.
// Bot: modules/tickets.ts, `POST /tickets/:ticketId/delete`.
use std::time::Duration;

use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{Actor, NotDone, said, said_with, settings_of, ticket_channel, transcript_writing};
use crate::{
    records::journal::{self, Event},
    setup::settings::TicketSettings,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_discord::server_content::{channel_changes, channels, server};
use entities_support::ticket::{ActiveModel, Model, TicketStatus};
use member_notifications::{
    kinds::TICKET_UPDATE,
    sending::{Notice, Severity, Ways, send_to_each},
};

/// Left to who is in the channel before it goes.
const LAST_SECOND: Duration = Duration::from_secs(1);

/// Deletes a ticket that has no channel. Who calls checked the right to.
pub(crate) async fn erase(
    engine: &AEngine,
    ticket: Model,
    actor: &Actor<'_>,
) -> Result<(), NotDone> {
    ticket.clone().delete(&engine.db).await?;
    let guild_id = &ticket.guild_id;
    journal::tell_ticket_event(engine, guild_id, &ticket, actor, Event::Deleted(None)).await;
    Ok(())
}

/// Deletes the channel of the ticket, once written down; gives the identifier of the
/// transcript, `None` when Discord no longer had the channel.
pub(crate) async fn remove_channel(
    engine: &AEngine,
    ticket: Model,
    channel_id: &str,
    actor: &Actor<'_>,
) -> Result<Option<String>, NotDone> {
    let db = &engine.db;
    // An outage of Discord isn't a channel gone: the ticket would lose it for good.
    let channel = channels::read(channel_id).await?;
    let Some(channel) = channel.filter(channels::Found::is_text) else {
        let guild_id = ticket.guild_id.clone();
        let mut without: ActiveModel = ticket.into();
        without.channel_id = Set(None);
        without.update(db).await?;
        tell_pages(&guild_id, live_updates::TICKETS);
        return Ok(None);
    };

    let lang = journal::spoken(engine, &ticket.guild_id).await;
    let settings = settings_of(engine, &ticket.guild_id, &lang, "y3_ticket_no_config").await?;
    let transcript_id = transcript_writing::write(db, &channel, &ticket, &settings).await?;
    let mut closed: ActiveModel = ticket.clone().into();
    closed.channel_id = Set(None);
    closed.status = Set(TicketStatus::Closed);
    closed.transcript_id = Set(Some(transcript_id.clone()));
    closed.update(db).await?;

    let reason = said_with(
        &lang,
        "y3_ticket_log_deleted_desc",
        &[("user", &ticket.username), ("id", actor.id)],
    );
    let channel_id = channel.id;
    tokio::spawn(async move {
        tokio::time::sleep(LAST_SECOND).await;
        let removed = channel_changes::remove(&channel_id, &reason).await;
        ticket_channel::log_failure(removed, "suppression du salon");
    });

    let address = transcript_writing::address_of(&transcript_id);
    send_transcript(db, &ticket, &settings, actor, &address, &lang).await;
    let log_channel = settings.ticket_log_channel_id.as_deref();
    let deleted = Event::Deleted(Some(&address));
    journal::tell(log_channel, &lang, &ticket, actor, deleted).await;
    Ok(Some(transcript_id))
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
    let server = server::server(&ticket.guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let name = server.map_or(ticket.guild_id.as_str(), |server| server.name.as_str());
    let title = said(lang, "y3_ticket_transcript_dm_title");
    let about = [
        ("reason", ticket.reason.as_str()),
        ("guild", name),
        ("url", address),
    ];
    let message = said_with(lang, "y3_ticket_transcript_dm_body", &about);
    let notice = Notice {
        guild_id: &ticket.guild_id,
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
