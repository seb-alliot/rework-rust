//! What the bot records of the server's messages, and for how long.
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{
        body::{Body, to_bytes},
        extract::FromRequest,
        http,
    },
    prelude::*,
    translation::t,
    utils::aliases::ADb,
};

use super::check_write;
use base_bot::relay::forward_to_bot;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::set_if_present;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::strings_in;
use entities_measures::message_log;
use entities_servers::guild;
use guild_core::{access::Own, save};

const USUAL_DAYS: i32 = 90;
const MOST_DAYS: f64 = 3650.0;
/// The largest settings read: the identifiers of a server's channels.
const LARGEST_BODY: usize = 64 * 1024;

/// The settings of the recording.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recording {
    enabled: bool,
    retention_days: i32,
    ignored_channels: Vec<String>,
    status: Option<Value>,
    cache_enabled: bool,
    /// The number of messages, which only [`state`] counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    total: Option<u64>,
}

/// What is recorded, with the number of messages.
pub async fn state(db: &ADb, guild_id: &str) -> Result<Value, DbErr> {
    let messages = search!(message_log::Entity => GuildId eq guild_id).count(db);
    let (messages, settings) = tokio::try_join!(messages, settings(db, guild_id))?;
    Ok(json!(Recording {
        total: Some(messages),
        ..settings
    }))
}

/// The recording columns of a server: enabled, days kept, ignored channels,
/// status, deleted messages remembered.
type Saved = (bool, i32, Option<Vec<String>>, Option<Value>, bool);

async fn settings(db: &ADb, guild_id: &str) -> Result<Recording, DbErr> {
    let saved: Option<Saved> = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::MessageLoggingEnabled,
            guild::Column::MessageLoggingRetentionDays,
            guild::Column::MessageLoggingIgnoredChannels,
            guild::Column::MessageLoggingStatus,
            guild::Column::MessageCacheEnabled,
        ])
        .filter(guild::Column::Id.eq(guild_id))
        .into_tuple()
        .one(db)
        .await?;
    let (enabled, days, ignored, status, remembers) =
        saved.unwrap_or((false, USUAL_DAYS, None, None, false));
    Ok(Recording {
        enabled,
        retention_days: days,
        ignored_channels: ignored.unwrap_or_default(),
        status,
        cache_enabled: remembers,
        total: None,
    })
}

/// `PATCH /message-logs/config`. Turned on, the recording starts with the
/// messages already on Discord, which only the bot can read: it then takes the
/// whole request. So it does when it must forget the messages it remembers.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    check_write(db, &member, "api.messages_config_admins_only").await?;

    let (parts, body) = request.into_parts();
    let Ok(body) = to_bytes(body, LARGEST_BODY).await else {
        return Ok(StatusCode::PAYLOAD_TOO_LARGE.into_response());
    };
    let copy = http::Request::from_parts(parts.clone(), Body::from(body.clone()));
    let sent = match JsonBody::from_request(copy, &()).await {
        Ok(JsonBody(sent)) => sent,
        Err(refusal) => return Ok(refusal),
    };
    let is_for_bot = sent.get("enabled") == Some(&Value::Bool(true))
        || sent.get("cacheEnabled") == Some(&Value::Bool(false));
    if is_for_bot {
        let request = http::Request::from_parts(parts, Body::from(body));
        return Ok(forward_to_bot(request).await);
    }
    let changed = change(db, guild_id, &sent).await;
    forget_server_at_once(&engine, guild_id).await;
    Ok(Json(changed?).into_response())
}

/// Stops the recording. Only the bot turns it on: it then reads what is already
/// on Discord.
pub async fn turn_off(engine: &AEngine, guild_id: &str) -> Result<(), DbErr> {
    let changes = guild::ActiveModel {
        message_logging_enabled: Set(false),
        ..Default::default()
    };
    let saved = save(&engine.db, guild_id, changes).await;
    forget_server_at_once(engine, guild_id).await;
    saved.map(|_| ())
}

/// Keeps the deleted and edited messages in the bot's memory. Only the bot stops
/// it: it then forgets those it holds.
pub async fn remember_deleted(engine: &AEngine, guild_id: &str) -> Result<(), DbErr> {
    let changes = guild::ActiveModel {
        message_cache_enabled: Set(true),
        ..Default::default()
    };
    let saved = save(&engine.db, guild_id, changes).await;
    forget_server_at_once(engine, guild_id).await;
    saved.map(|_| ())
}

/// Changes the fields sent, and gives the settings back.
async fn change(db: &ADb, guild_id: &str, sent: &Value) -> Result<Recording, Failure> {
    let enabled = sent.get("enabled").and_then(Value::as_bool);
    let remembers = sent.get("cacheEnabled").and_then(Value::as_bool);
    let days = sent.get("retentionDays").and_then(Value::as_f64);
    let days = days.map(|days| days.floor().clamp(0.0, MOST_DAYS) as i32);
    let ignored = sent
        .get("ignoredChannels")
        .filter(|channels| channels.is_array())
        .map(|channels| strings_in(channels).map(str::to_string).collect::<Vec<_>>());
    if enabled.is_none() && remembers.is_none() && days.is_none() && ignored.is_none() {
        return Err(Failure::refused(
            StatusCode::BAD_REQUEST,
            &t("api.no_valid_field"),
        ));
    }
    let changes = guild::ActiveModel {
        message_logging_enabled: set_if_present(enabled),
        message_cache_enabled: set_if_present(remembers),
        message_logging_retention_days: set_if_present(days),
        message_logging_ignored_channels: set_if_present(ignored.map(Some)),
        ..Default::default()
    };
    save(db, guild_id, changes).await?;
    Ok(settings(db, guild_id).await?)
}
