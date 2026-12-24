//! The events planned on a Discord server.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    cache::shared_with_bot::{keep, kept},
    common::{web::sent_values::date_in, writing::format::iso_date},
    discord::requests::api::as_bot,
};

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
fn event_as_json(guild_id: &str, event: &Planned) -> Value {
    let date = |text: &Option<String>| {
        let date = text.as_deref().and_then(date_in);
        date.as_ref().map(iso_date)
    };
    let place = event.entity_metadata.as_ref();
    json!({
        "id": event.id,
        "name": event.name,
        "description": event.description,
        "start": date(&event.scheduled_start_time),
        "end": date(&event.scheduled_end_time),
        "status": event.status,
        "location": place.and_then(|place| place.location.as_ref()),
        "channelId": event.channel_id,
        "userCount": event.user_count,
        "url": format!("https://discord.com/events/{guild_id}/{}", event.id),
    })
}

/// The events of the server, read where the bot keeps them first. Empty
/// when Discord doesn't give them: it isn't asked again before a minute.
pub async fn of_server(engine: &AEngine, guild_id: &str) -> Vec<Value> {
    let key = format!("guild:{guild_id}:planning-discord-events");
    if let Some(Value::Array(events)) = kept(engine, &key).await {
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
    let events: Vec<Value> = events
        .iter()
        .map(|event| event_as_json(guild_id, event))
        .collect();
    keep(engine, &key, &json!(events), KEPT_SECONDS).await;
    events
}

/// How many members said they were interested, by event. Without an event to
/// look for, Discord isn't asked.
pub async fn interested(engine: &AEngine, guild_id: &str, wanted: &[&str]) -> HashMap<String, i64> {
    if wanted.iter().all(|event_id| event_id.is_empty()) {
        return HashMap::new();
    }
    of_server(engine, guild_id)
        .await
        .iter()
        .filter_map(|event| {
            let event_id = event["id"].as_str()?;
            Some((event_id.to_string(), event["userCount"].as_i64()?))
        })
        .collect()
}
