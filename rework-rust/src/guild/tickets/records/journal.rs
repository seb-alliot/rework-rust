//! The journal of the tickets: what the staff does to one, told in the channel
//! the server chose for it.
use runique::chrono::SecondsFormat;
use runique::{prelude::*, translation::Lang};

pub(crate) use super::journal_events::Event;
use crate::cycle::Actor;
use base_bot::told::{
    business_events::announce,
    live_updates::{self, tell_pages},
};
use base_database::db::{now, read_column};
use base_discord::{
    requests::messages::{self, Embed, Message},
    server_content::channels,
};
use base_redis::server_language;
use entities_servers::guild;
use entities_support::ticket;
use guild_core::language;

/// The bot's colours.
pub(crate) const PRIMARY: u32 = 0x58_65_f2;
pub(crate) const SUCCESS: u32 = 0x57_f2_87;
pub(crate) const WARNING: u32 = 0xfe_e7_5c;
pub(crate) const DANGER: u32 = 0xed_42_45;

/// The language the bot speaks on the server of the ticket.
// Bot: ticketService.ts, `ticketLocale`.
pub(crate) async fn spoken(engine: &AEngine, guild_id: &str) -> Lang {
    let chosen = server_language::chosen(engine, guild_id).await;
    language::spoken(guild_id, chosen.as_deref()).await
}

/// A date as an embed takes one.
pub(crate) fn timestamp(date: NaiveDateTime) -> String {
    date.and_utc().to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// The foot of every message about a ticket.
pub(crate) fn message_footer(ticket_id: &str) -> String {
    format!("Kotbo · Ticket ID: {ticket_id}")
}

/// Tells the event in the journal of `settings_of`, the server whose dashboard
/// is open. Never fails: a journal out of reach doesn't undo what was done.
pub(crate) async fn tell_ticket_event(
    engine: &AEngine,
    settings_of: &str,
    ticket: &ticket::Model,
    actor: &Actor<'_>,
    event: Event<'_>,
) {
    let chosen = read_column::<guild::Entity, Option<String>>(
        &engine.db,
        guild::Column::TicketLogChannelId,
        (guild::Column::Id, settings_of),
    )
    .await;
    let chosen = chosen.unwrap_or_else(|error| {
        tracing::error!(%error, "salon du journal des tickets illisible");
        None
    });
    let channel_id = chosen.flatten();
    let lang = spoken(engine, &ticket.guild_id).await;
    tell(channel_id.as_deref(), &lang, ticket, actor, event).await;
}

/// Tells the event to the pages and to who listens to the tickets, then in the
/// journal `channel_id` when the server has one.
// Bot: ticketService.ts, `logTicketEvent`.
pub(crate) async fn tell(
    channel_id: Option<&str>,
    lang: &Lang,
    ticket: &ticket::Model,
    actor: &Actor<'_>,
    event: Event<'_>,
) {
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    if let Some(told) = event.announced(ticket, actor.id) {
        announce(&ticket.guild_id, &told);
    }
    let Some(channel_id) = channel_id.filter(|id| !id.is_empty()) else {
        return;
    };
    let embed = Embed {
        footer: Some(message_footer(&ticket.id)),
        timestamp: timestamp(event.at(ticket).unwrap_or_else(now)),
        ..event.embed(lang, ticket, actor)
    };
    write(channel_id, &ticket.guild_id, embed).await;
}

/// Writes `embed` in the journal. The channel has to be one of the server: the
/// setting comes from the dashboard, and the bot can write on other servers.
pub(crate) async fn write(channel_id: &str, guild_id: &str, embed: Embed) {
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => {}
        Ok(None) => {
            tracing::warn!(channel_id, "salon du journal des tickets inutilisable");
            return;
        }
        Err(error) => {
            tracing::warn!(%error, channel_id, "salon du journal des tickets illisible");
            return;
        }
    }
    if let Err(error) = messages::post(channel_id, &Message::embed(embed)).await {
        tracing::error!(%error, "journal des tickets non écrit");
    }
}
