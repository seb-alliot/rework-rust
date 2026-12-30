//! The bots the owner lets in, each once and within ten minutes: in Redis, under the key
//! and in the shape of the TypeScript bot, so that a change of hands forgets none.
// Bot: autoModService.ts, `grantBotBypass`, `listBotBypasses`, `consumeBotBypass`.
use redis::{AsyncCommands, RedisError, aio::ConnectionManager};
use runique::prelude::{AEngine, Deserialize, HashMap, Serialize, Utc, serde_json, tracing};

use crate::turns::wait_for_turn;
use base_redis::connection::shared_redis;
use discord_shared::failures::Failed;

const LASTS_SECONDS: u64 = 10 * 60;
const LASTS_MS: i64 = 10 * 60 * 1000;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bypass {
    /// Who let the bot in.
    pub by: String,
    /// In milliseconds.
    pub expires_at: i64,
}

/// By the number of the bot.
type Bypasses = HashMap<String, Bypass>;

/// Lets the bot in once; gives until when, in milliseconds.
pub async fn grant(
    engine: &AEngine,
    guild_id: &str,
    bot_id: &str,
    by: &str,
) -> Result<i64, Failed> {
    let _turn = wait_for_turn(turn_of(guild_id)).await;
    let mut redis = opened(engine)?;
    let mut bypasses = read(&mut redis, guild_id).await?;
    let expires_at = Utc::now().timestamp_millis() + LASTS_MS;
    let by = by.to_string();
    bypasses.insert(bot_id.to_string(), Bypass { by, expires_at });
    write(&mut redis, guild_id, &bypasses).await?;
    Ok(expires_at)
}

/// Those still valid, the first to expire first.
pub async fn list(engine: &AEngine, guild_id: &str) -> Result<Vec<(String, Bypass)>, Failed> {
    let bypasses = read(&mut opened(engine)?, guild_id).await?;
    let mut bypasses: Vec<_> = bypasses.into_iter().collect();
    bypasses.sort_by_key(|(_, bypass)| bypass.expires_at);
    Ok(bypasses)
}

/// Who let this bot in: it is only good once. Out of reach, nobody did.
pub async fn consume(engine: &AEngine, guild_id: &str, bot_id: &str) -> Option<String> {
    let consumed = take(engine, guild_id, bot_id).await;
    consumed.unwrap_or_else(|error| {
        tracing::error!(%error, guild_id, bot_id, "autorisations de bots hors d'atteinte");
        None
    })
}

async fn take(engine: &AEngine, guild_id: &str, bot_id: &str) -> Result<Option<String>, Failed> {
    let _turn = wait_for_turn(turn_of(guild_id)).await;
    let mut redis = opened(engine)?;
    let mut bypasses = read(&mut redis, guild_id).await?;
    let Some(bypass) = bypasses.remove(bot_id) else {
        return Ok(None);
    };
    // The bot comes in even so: the owner did let it.
    if let Err(error) = write(&mut redis, guild_id, &bypasses).await {
        tracing::error!(%error, guild_id, bot_id, "autorisation de bot utilisée mais gardée");
    }
    Ok(Some(bypass.by))
}

/// The list is read then written whole: one at a time by server.
fn turn_of(guild_id: &str) -> String {
    format!("bot-bypasses:{guild_id}")
}

fn key_of(guild_id: &str) -> String {
    format!("antibot:bypass:{guild_id}")
}

fn opened(engine: &AEngine) -> Result<ConnectionManager, Failed> {
    shared_redis(engine).ok_or(Failed::Undelivered("Redis n'est pas réglé"))
}

fn silent(error: RedisError) -> Failed {
    tracing::error!(%error, "Redis ne garde pas les autorisations de bots");
    Failed::Undelivered("Redis ne répond pas")
}

async fn read(redis: &mut ConnectionManager, guild_id: &str) -> Result<Bypasses, Failed> {
    let text: Option<String> = redis.get(key_of(guild_id)).await.map_err(silent)?;
    let Some(text) = text else {
        return Ok(Bypasses::new());
    };
    let mut bypasses: Bypasses = serde_json::from_str(&text)
        .inspect_err(|error| tracing::error!(%error, guild_id, "autorisations de bots illisibles"))
        .unwrap_or_default();
    let now = Utc::now().timestamp_millis();
    bypasses.retain(|_, bypass| bypass.expires_at > now);
    Ok(bypasses)
}

async fn write(
    redis: &mut ConnectionManager,
    guild_id: &str,
    bypasses: &Bypasses,
) -> Result<(), Failed> {
    let text = serde_json::to_string(bypasses)
        .map_err(|_| Failed::Undelivered("autorisations de bots impossibles à écrire"))?;
    let kept = redis.set_ex(key_of(guild_id), text, LASTS_SECONDS).await;
    kept.map_err(silent)
}
