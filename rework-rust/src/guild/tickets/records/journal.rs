//! The journal of the tickets: what the staff does to one, told in the channel
//! the server chose for it.
use chrono::SecondsFormat;
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::Lang};

use crate::handling::one_ticket::Actor;
use base_cache as cache;
use base_database::db::{now, read_column};
use base_discord::{
    requests::messages::{self, Embed},
    server_content::channels,
};
use entities_servers::guild;
use entities_support::ticket;
use guild_core::language;

/// The bot's colours.
pub(crate) const PRIMARY: u32 = 0x58_65_f2;
pub(crate) const SUCCESS: u32 = 0x57_f2_87;
const WARNING: u32 = 0xfe_e7_5c;

/// What happened to the ticket.
pub(crate) enum Event<'a> {
    /// Kept from deletion, until then when there is an end.
    Locked(Option<NaiveDateTime>),
    Unlocked,
    /// Its channel took this name, at that time.
    Renamed(&'a str, NaiveDateTime),
    Unarchived,
}

/// The language the bot speaks on the server of the ticket.
// Bot: ticketService.ts, `ticketLocale`.
pub(crate) async fn spoken(engine: &AEngine, guild_id: &str) -> Lang {
    let chosen = cache::server_language::chosen(engine, guild_id).await;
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
// Bot: ticketService.ts, `logTicketEvent`.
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
    let Some(channel_id) = chosen.ok().flatten().flatten() else {
        return;
    };
    // The channel has to be one of the ticket's own server: the setting comes
    // from the dashboard, and the bot can write on other servers.
    let Ok(Some(journal)) = channels::read(&channel_id).await else {
        tracing::warn!(channel_id, "salon du journal des tickets introuvable");
        return;
    };
    if journal.guild_id.as_deref() != Some(&ticket.guild_id) || !journal.takes_messages() {
        tracing::warn!(channel_id, "salon du journal des tickets inutilisable");
        return;
    }

    let lang = spoken(engine, &ticket.guild_id).await;
    let said = |key: &str| lang.get(&format!("bot.y3_ticket_{key}")).into_owned();
    // The member's own name goes in last: it could hold another placeholder.
    let about_owner = |key: &str| {
        said(key)
            .replace("{id}", actor.id)
            .replace("{user}", &ticket.username)
    };
    let creator = (said("f_creator"), format!("<@{}>", ticket.user_id), true);
    let by = |key: &str| (said(key), format!("<@{}>", actor.id), true);
    let mut at = now();
    let (title, description, color, fields) = match event {
        Event::Locked(until) => {
            let end = until.map_or_else(
                || said("no_expiry"),
                |until| format!("<t:{}:f>", until.and_utc().timestamp()),
            );
            (
                said("log_locked_title"),
                about_owner("log_locked_desc"),
                WARNING,
                vec![creator, by("f_locked_by"), (said("f_expiry"), end, true)],
            )
        }
        Event::Unlocked => (
            said("log_unlocked_title"),
            about_owner("log_unlocked_desc"),
            PRIMARY,
            vec![creator, by("f_unlocked_by")],
        ),
        Event::Unarchived => (
            said("log_unarchived_title"),
            about_owner("log_unarchived_desc"),
            PRIMARY,
            vec![creator, by("f_unarchived_by")],
        ),
        Event::Renamed(name, renamed_at) => {
            at = renamed_at;
            let channel = ticket.channel_id.as_deref().unwrap_or("null");
            let description = said("log_renamed_desc")
                .replace("{channelId}", channel)
                .replace("{name}", name)
                .replace("{id}", actor.id);
            (
                said("log_renamed_title"),
                description,
                PRIMARY,
                vec![creator, by("f_renamed_by")],
            )
        }
    };
    let embed = Embed {
        title,
        description: Some(description),
        color,
        fields,
        footer: Some(message_footer(&ticket.id)),
        timestamp: timestamp(at),
        ..Embed::default()
    };
    let message = json!({
        "embeds": [embed.written()],
        "allowed_mentions": { "parse": [] },
    });
    if let Err(error) = messages::send(&channel_id, &message).await {
        tracing::error!(%error, "journal des tickets non écrit");
    }
}
