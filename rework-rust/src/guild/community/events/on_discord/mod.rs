//! What Discord shows of an event: its message, its announcement and the event planned
//! there. The bot writes them in French whatever the server speaks, except the messages
//! of the quizzes and the texts of the seasons and of the teams.
// Bot: eventService.ts, quizMessage.ts, customEventDiscord.ts, seasonalEventService.ts.
pub(crate) mod announcement;
pub(crate) mod planned_event;
pub(crate) mod quiz_message;
pub mod seasons;

use runique::{chrono::SecondsFormat, prelude::*};

use crate::seasonal_settings;
use planned_event::is_announced;

pub use planned_event::start_of;

use base_discord::{
    DiscordError,
    requests::messages::{self, Embed},
    server_content::{channels, server},
};
use base_writing::{
    format::strings_in,
    sent_values::{cut_text, length},
};
use entities_community_life::event::Model;
use guild_core::placeholders::with_mentions;

pub const RUNNING: u32 = 0x58_65_F2;
pub const OVER: u32 = 0x57_F2_87;

// What Discord takes.
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 4096;

/// `text` within `most` signs, three dots at its end when it was longer.
pub fn shortened(text: &str, most: usize) -> String {
    if length(text) <= most {
        text.to_string()
    } else {
        format!("{}...", cut_text(text, most.saturating_sub(3)))
    }
}

pub fn embed(title: &str, description: Option<String>, color: u32) -> Embed {
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    Embed {
        title: shortened(title, LONGEST_TITLE),
        description: description.map(|text| shortened(&text, LONGEST_DESCRIPTION)),
        color,
        timestamp: now,
        ..Embed::default()
    }
}

/// `text` with the channels and roles it names; `None` for an empty one.
pub(crate) async fn described(guild_id: &str, text: Option<&str>) -> Option<String> {
    let text = text.filter(|text| !text.is_empty())?;
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    Some(server.map_or_else(|| text.to_string(), |server| with_mentions(text, server)))
}

/// The server an event happens on. Its line names another one in a network: the one whose
/// data they share.
pub async fn held_on(event: &Model) -> Result<String, DiscordError> {
    let channel_id = if is_announced(&event.kind) {
        event.announcement_channel_id.clone()
    } else {
        event.channel_id.clone()
    };
    let channel_id = channel_id.filter(|id| !id.is_empty()).or_else(|| {
        let settings = seasonal_settings::egg_hunt(event.config.as_ref());
        strings_in(&settings["channelIds"]).next().map(String::from)
    });
    let found = match channel_id {
        Some(channel_id) => channels::read(&channel_id).await?,
        None => None,
    };
    let server = found.and_then(|channel| channel.guild_id);
    Ok(server.unwrap_or_else(|| event.guild_id.clone()))
}

/// The channel `id`, when it is of the server and can be written in.
pub async fn place(guild_id: &str, id: Option<&str>) -> Result<Option<String>, DiscordError> {
    let Some(id) = id.filter(|id| !id.is_empty()) else {
        return Ok(None);
    };
    let found = channels::to_write_in(guild_id, id).await?;
    Ok(found.map(|channel| channel.id))
}

/// Takes a message away. One already gone, or whose channel is, is no failure; another
/// is only logged.
pub async fn take_away(guild_id: &str, channel_id: Option<&str>, message_id: Option<&str>) {
    let Some(message_id) = message_id.filter(|id| !id.is_empty()) else {
        return;
    };
    let removed = async {
        match place(guild_id, channel_id).await? {
            Some(channel_id) => messages::remove(&channel_id, message_id, "").await,
            None => Ok(()),
        }
    };
    if let Err(error) = removed.await {
        tracing::warn!(%error, guild_id, "message d'un événement non supprimé");
    }
}
