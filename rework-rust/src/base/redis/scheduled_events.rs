//! The events planned on a Discord server.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use crate::shared_with_bot::{keep, kept_as};
use base_discord::requests::api::as_bot;
use base_writing::{format::iso_date, sent_values::date_in};

/// The bot keeps the events a minute, for its calendar too.
const KEPT_SECONDS: u64 = 60;

#[derive(Deserialize)]
struct Place {
    location: Option<String>,
}

#[derive(Deserialize)]
struct Planned {
    id: String,
    name: String,
    description: Option<String>,
    scheduled_start_time: Option<String>,
    scheduled_end_time: Option<String>,
    status: u8,
    entity_metadata: Option<Place>,
    channel_id: Option<String>,
    user_count: Option<i64>,
}

/// An event as the bot writes it (`discordEvents.ts`).
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordEvent {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// ISO dates.
    pub start: Option<String>,
    pub end: Option<String>,
    pub status: u8,
    pub location: Option<String>,
    pub channel_id: Option<String>,
    /// How many members said they were interested.
    pub user_count: Option<i64>,
    pub url: String,
}

impl DiscordEvent {
    fn of(guild_id: &str, event: Planned) -> Self {
        let date = |text: Option<String>| {
            let date = text.as_deref().and_then(date_in);
            date.as_ref().map(iso_date)
        };
        Self {
            url: format!("https://discord.com/events/{guild_id}/{}", event.id),
            id: event.id,
            name: event.name,
            description: event.description,
            start: date(event.scheduled_start_time),
            end: date(event.scheduled_end_time),
            status: event.status,
            location: event.entity_metadata.and_then(|place| place.location),
            channel_id: event.channel_id,
            user_count: event.user_count,
        }
    }
}

/// [`planned`] for those who read the events as JSON.
pub async fn of_server(engine: &AEngine, guild_id: &str) -> Vec<Value> {
    let events = planned(engine, guild_id).await;
    let events = events.iter().map(serde_json::to_value);
    events
        .map(|event| event.expect("an event holds texts and numbers only"))
        .collect()
}

/// The events of the server, read where the bot keeps them first. Empty
/// when Discord doesn't give them: it isn't asked again before a minute.
pub async fn planned(engine: &AEngine, guild_id: &str) -> Vec<DiscordEvent> {
    let key = format!("guild:{guild_id}:planning-discord-events");
    if let Some(events) = kept_as(engine, &key).await {
        return events;
    }
    let path = format!("/guilds/{guild_id}/scheduled-events?with_user_count=true");
    let events: Vec<Planned> = match as_bot(&path).await {
        Ok(events) => events,
        Err(error) => {
            tracing::warn!(%error, guild_id, "événements Discord illisibles");
            Vec::new()
        }
    };
    let events: Vec<DiscordEvent> = events
        .into_iter()
        .map(|event| DiscordEvent::of(guild_id, event))
        .collect();
    keep(engine, &key, &events, KEPT_SECONDS).await;
    events
}

/// How many members said they were interested, by event. Without an event to
/// look for, Discord isn't asked.
pub async fn interested(engine: &AEngine, guild_id: &str, wanted: &[&str]) -> HashMap<String, i64> {
    if wanted.iter().all(|event_id| event_id.is_empty()) {
        return HashMap::new();
    }
    planned(engine, guild_id)
        .await
        .into_iter()
        .filter_map(|event| Some((event.id, event.user_count?)))
        .collect()
}
