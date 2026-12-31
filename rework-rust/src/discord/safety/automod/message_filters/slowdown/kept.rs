//! The slow modes to lift, in Redis: a restart doesn't leave a channel slow for good.
use redis::{AsyncCommands, RedisResult};
use runique::{
    chrono::Utc,
    prelude::{AEngine, Deserialize, Duration, HashMap, Serialize, serde_json, tokio, tracing},
};

use base_discord::{
    DiscordError,
    server_content::channel_changes::{ChannelSettings, edit, settings_of},
};
use base_redis::connection::shared_redis;
use base_settings::SETTINGS;
use discord_shared::checks::failures::Failed;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slowed {
    pub channel_id: String,
    /// What the bot set, and what was there before.
    pub seconds: u32,
    pub previous: u32,
    /// Written in the journal of Discord once it is lifted.
    pub end_reason: String,
    /// In milliseconds.
    pub due_at: i64,
}

impl Slowed {
    fn name(&self) -> String {
        format!("{}:{}:{}", self.channel_id, self.seconds, self.due_at)
    }
}

/// One list by application: two bots may share a Redis.
fn list() -> String {
    format!("automod-slowmodes:{}", SETTINGS.discord_client_id)
}

/// Lifts the slow mode after `lasts`.
pub async fn lift_after(engine: &AEngine, slowed: Slowed, lasts: Duration) {
    let is_kept = keep(engine, &slowed).await;
    let engine = engine.clone();
    tokio::spawn(async move {
        tokio::time::sleep(lasts).await;
        // Another start of the bot may have lifted it.
        if !is_kept || take(&engine, &slowed.name()).await {
            lift(&engine, &slowed).await;
        }
    });
}

async fn keep(engine: &AEngine, slowed: &Slowed) -> bool {
    let (Some(mut redis), Ok(text)) = (shared_redis(engine), serde_json::to_string(slowed)) else {
        return false;
    };
    let kept: RedisResult<usize> = redis.hset(list(), slowed.name(), text).await;
    kept.inspect_err(|error| tracing::warn!(%error, "mode lent d'AutoMod non retenu"))
        .is_ok()
}

/// `true` for the only one who has to lift it. Redis silent, whoever asks does.
async fn take(engine: &AEngine, name: &str) -> bool {
    let Some(mut redis) = shared_redis(engine) else {
        return true;
    };
    let taken: RedisResult<usize> = redis.hdel(list(), name).await;
    taken.map_or(true, |taken| taken > 0)
}

/// Lifts those whose end came while the bot was stopped.
pub async fn lift_overdue(engine: &AEngine) -> Result<(), Failed> {
    let Some(mut redis) = shared_redis(engine) else {
        return Err(Failed::Undelivered("Redis n'est pas réglé"));
    };
    let kept: RedisResult<HashMap<String, String>> = redis.hgetall(list()).await;
    let kept = kept.map_err(|error| {
        tracing::warn!(%error, "modes lents d'AutoMod illisibles");
        Failed::Undelivered("Redis ne répond pas")
    })?;
    let now = Utc::now().timestamp_millis();
    for (name, text) in kept {
        let slowed = serde_json::from_str::<Slowed>(&text)
            .inspect_err(|error| tracing::error!(%error, name, "mode lent d'AutoMod illisible"))
            .ok();
        if slowed.as_ref().is_some_and(|slowed| slowed.due_at > now) {
            continue;
        }
        if take(engine, &name).await
            && let Some(slowed) = slowed
        {
            lift(engine, &slowed).await;
        }
    }
    Ok(())
}

async fn lift(engine: &AEngine, slowed: &Slowed) {
    let Err(error) = put_back(slowed).await else {
        return;
    };
    let channel_id = slowed.channel_id.as_str();
    tracing::warn!(%error, channel_id, "mode lent d'AutoMod non levé");
    // Discord didn't answer: [`lift_overdue`] tries again. What it refuses, it would
    // refuse again.
    if matches!(error, DiscordError::Unavailable(_)) {
        keep(engine, slowed).await;
    }
}

/// A moderator who changed the slow mode meanwhile keeps the last word.
async fn put_back(slowed: &Slowed) -> Result<(), DiscordError> {
    let channel_id = slowed.channel_id.as_str();
    let now = settings_of(channel_id).await?.seconds_between_messages;
    if now != Some(slowed.seconds) {
        return Ok(());
    }
    let before = ChannelSettings {
        seconds_between_messages: Some(slowed.previous),
        ..ChannelSettings::default()
    };
    edit(channel_id, &before, &slowed.end_reason).await
}
