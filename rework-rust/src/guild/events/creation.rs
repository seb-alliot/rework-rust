//! `POST /events`: a new event, a draft until it is published. One that is
//! shown among the Discord events from its creation belongs to the bot, which
//! then takes the whole request.
use runique::axum::{body::Body, http};
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::ActiveValue;

use super::{EVENTS, seasonal_settings};
use base::{
    bot::{
        relay::forward_to_bot,
        told::live_updates::{self, tell_pages},
    },
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::{db::short_id, whole_row::whole_row},
        web::{
            request::json_and_request,
            response::{Failure, refused_by_rule},
            sent_values::{date_in, is_truthy, text},
        },
    },
    discord::server_content::channels,
};
use entities_community_life::event::{ActiveModel, EventType, Model};
use entities_questionnaires::custom_form as form;
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

/// What the publication reads again, kept as it is sent.
const KEPT_SETTINGS: [&str; 5] = [
    "createDiscordEvent",
    "location",
    "endTime",
    "maxEntries",
    "reminderMinutes",
];

fn bad_request(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

pub async fn create(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    Sections::of(db, &member, EVENTS).await?;
    let (sent, request) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    if text(sent.get("title")).is_empty() {
        return Err(bad_request("api.event_title_missing"));
    }
    check_channels(guild_id, &sent).await?;
    let kind = kind_in(&sent)?;
    let is_announced = matches!(kind, EventType::Custom | EventType::Tournament);
    let data_id = data_server(db, guild_id).await;
    let row = ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id.clone()),
        kind: Set(kind.clone()),
        ..described(&sent, &kind)?
    };
    check_form(db, &data_id, &row).await?;

    let is_sent = |name: &str| sent.get(name).is_some_and(is_truthy);
    if is_announced && is_sent("createDiscordEvent") && is_sent("startTime") {
        return Ok(forward_to_bot(request).await);
    }
    let event = add(&engine, guild_id, row).await?;
    let answer = json!({ "event": whole_row(&event) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// Creates a draft of this kind, with its usual settings, and gives its
/// identifier.
pub async fn add_draft(
    engine: &AEngine,
    member: &InGuild,
    kind: EventType,
    title: &str,
) -> Result<String, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    Sections::of(db, member, EVENTS).await?;
    let sent = json!({ "title": title, "description": "" });
    let row = ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_server(db, guild_id).await),
        kind: Set(kind.clone()),
        ..described(&sent, &kind)?
    };
    Ok(add(engine, guild_id, row).await?.id)
}

async fn add(engine: &AEngine, guild_id: &str, row: ActiveModel) -> Result<Model, Failure> {
    let event = row.insert(&engine.db).await.map_err(refused_by_rule)?;
    forget_server_at_once(engine, guild_id).await;
    tell_pages(guild_id, live_updates::EVENTS);
    Ok(event)
}

/// Refuses a channel of another server.
async fn check_channels(guild_id: &str, sent: &Value) -> Result<(), Failure> {
    for name in ["channelId", "announcementChannelId"] {
        let id = sent.get(name).and_then(Value::as_str);
        if let Some(id) = id.filter(|id| !id.is_empty())
            && !channels::is_of_server(id, guild_id).await?
        {
            return Err(bad_request("api.event_channel_not_found"));
        }
    }
    Ok(())
}

/// Refuses a form of another server: its questions would show here.
async fn check_form(db: &ADb, data_id: &str, row: &ActiveModel) -> Result<(), Failure> {
    let ActiveValue::Set(Some(form_id)) = &row.form_id else {
        return Ok(());
    };
    let found = form::Entity::find_by_id(form_id.as_str())
        .filter(form::Column::GuildId.eq(data_id))
        .count(db)
        .await?;
    if found == 0 {
        return Err(bad_request("api.custom_form_not_found"));
    }
    Ok(())
}

fn kind_in(sent: &Value) -> Result<EventType, Failure> {
    let name = sent.get("type").and_then(Value::as_str).unwrap_or_default();
    name.parse::<EventType>()
        .ok()
        // It also reads the names the kinds have in Rust.
        .filter(|kind| kind.db_value() == name)
        .ok_or_else(|| bad_request("api.event_type_invalid"))
}

/// A text left out or `null` is none.
fn optional(sent: &Value, name: &str) -> Result<Option<String>, Failure> {
    match sent.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(bad_request("api.payload_invalid")),
    }
}

/// What is saved of an event depends on its kind: the rest is left out.
fn described(sent: &Value, kind: &EventType) -> Result<ActiveModel, Failure> {
    let title = sent.get("title").and_then(Value::as_str);
    let row = ActiveModel {
        title: Set(title.unwrap_or_default().to_string()),
        description: Set(optional(sent, "description")?),
        ..Default::default()
    };
    let config = match kind {
        EventType::Custom | EventType::Tournament => return announced(sent, row),
        EventType::Quiz | EventType::Ctf => None,
        EventType::Advent => Some(seasonal_settings::advent(sent.get("config"))),
        EventType::EggHunt => Some(seasonal_settings::egg_hunt(sent.get("config"))),
    };
    Ok(ActiveModel {
        channel_id: Set(optional(sent, "channelId")?),
        config: Set(config),
        ..row
    })
}

/// An event members sign up to. With a date, the bot publishes it by itself
/// when it comes: one it couldn't read would never be.
fn announced(sent: &Value, row: ActiveModel) -> Result<ActiveModel, Failure> {
    let chosen = |name: &str| sent.get(name).filter(|sent| is_truthy(sent));
    let start = match chosen("startTime") {
        None => None,
        Some(start) => {
            let start = start.as_str().filter(|start| date_in(start).is_some());
            let start = start.ok_or_else(|| bad_request("api.event_start_unreadable"))?;
            Some(start.to_string())
        }
    };
    let form_id = match chosen("formId") {
        None => None,
        Some(_) => optional(sent, "formId")?,
    };
    let (trigger, status) = if start.is_some() {
        (Some("SCHEDULED"), "PENDING")
    } else {
        (None, "TRIGGERED")
    };
    let settings: Map<String, Value> = KEPT_SETTINGS
        .into_iter()
        .filter_map(|name| Some((name.to_string(), sent.get(name)?.clone())))
        .collect();
    Ok(ActiveModel {
        announcement_channel_id: Set(optional(sent, "announcementChannelId")?),
        form_id: Set(form_id),
        trigger_type: Set(trigger.map(str::to_string)),
        trigger_value: Set(start),
        trigger_status: Set(status.to_string()),
        config: Set(Some(Value::Object(settings))),
        ..row
    })
}
