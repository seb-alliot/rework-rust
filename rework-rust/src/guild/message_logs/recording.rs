//! What the bot records of the server's messages, and for how long.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::check_write;
use base_bot::told::after_write::{MESSAGE_RECORDING, tell_bot_about};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::set_if_present;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::strings_in;
use entities_measures::message_log;
use entities_servers::guild;
use guild_core::{access::Own, save};

const USUAL_DAYS: i32 = 90;
const MOST_DAYS: f64 = 3650.0;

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
    let saved: Option<Saved> = search!(guild::Entity => Id eq guild_id)
        .into_select()
        .select_only()
        .columns([
            guild::Column::MessageLoggingEnabled,
            guild::Column::MessageLoggingRetentionDays,
            guild::Column::MessageLoggingIgnoredChannels,
            guild::Column::MessageLoggingStatus,
            guild::Column::MessageCacheEnabled,
        ])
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

/// `PATCH /message-logs/config`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    check_write(&engine.db, &member, "api.messages_config_admins_only").await?;
    let recording = change(&engine, &member.guild_id, &sent).await?;
    Ok(Json(recording).into_response())
}

/// Saves the settings `sent`, for whoever the caller let do it.
pub async fn save_sent(engine: &AEngine, guild_id: &str, sent: &Value) -> Result<(), Failure> {
    change(engine, guild_id, sent).await.map(|_| ())
}

/// Starts or stops the recording of the messages.
pub async fn record(engine: &AEngine, guild_id: &str, is_on: bool) -> Result<(), Failure> {
    save_sent(engine, guild_id, &json!({ "enabled": is_on })).await
}

/// Whether the bot holds the deleted and edited messages in its memory.
pub async fn remember_deleted(
    engine: &AEngine,
    guild_id: &str,
    is_on: bool,
) -> Result<(), Failure> {
    save_sent(engine, guild_id, &json!({ "cacheEnabled": is_on })).await
}

/// Changes the fields sent, and gives the settings back.
async fn change(engine: &AEngine, guild_id: &str, sent: &Value) -> Result<Recording, Failure> {
    let db = &engine.db;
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
    forget_server_at_once(engine, guild_id).await;
    let (starts, forgets) = (enabled == Some(true), remembers == Some(false));
    if starts || forgets {
        let about = json!({ "startsReading": starts, "forgetsDeleted": forgets });
        tell_bot_about(guild_id, MESSAGE_RECORDING, about);
    }
    Ok(settings(db, guild_id).await?)
}
