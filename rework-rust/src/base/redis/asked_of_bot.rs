//! What the dashboard asks of the Rust bot, a process of its own: a list in Redis, which
//! the bot empties, and one key by answer. Only for what the bot holds in memory, such as
//! the temporary voice channels: all the rest is written without it.
use redis::{AsyncCommands, RedisError, RedisResult, aio::ConnectionManager, pipe};
use runique::prelude::serde_json::{self, Value};
use runique::prelude::{AEngine, Duration, Utc, Uuid, tokio, tracing};
use serde::{Deserialize, Serialize};

use crate::connection::shared_redis;
use base_settings::SETTINGS;

/// An answer nobody came for goes away by itself.
const KEPT_SECONDS: u64 = 60;
/// Each thing asked puts back the end of the whole list: as long as what waits the longest,
/// the events of the automations (`tellRustBotEvent` of `askRustBot.ts`).
const LIST_KEPT_SECONDS: i64 = 600;
const BETWEEN_LOOKS: Duration = Duration::from_millis(100);
/// Below what a connection waits for an answer.
const LISTENING_SECONDS: f64 = 1.0;

/// The set of what the Rust bot took over from the TypeScript one.
pub fn taken_over() -> String {
    format!("discord-owner:{}", SETTINGS.discord_client_id)
}

fn waiting_list() -> String {
    format!("discord-asked:{}", SETTINGS.discord_client_id)
}

fn answer_to(id: &str) -> String {
    format!("discord-answer:{id}")
}

#[derive(Serialize, Deserialize)]
pub struct AskedOfBot {
    pub id: String,
    /// The key of the module it is for.
    pub module: String,
    pub name: String,
    pub guild_id: String,
    pub body: Value,
    /// When who asked stops waiting, in milliseconds: nothing is done after.
    until: i64,
}

impl AskedOfBot {
    pub fn is_too_late(&self) -> bool {
        Utc::now().timestamp_millis() >= self.until
    }
}

/// Why there is no answer.
#[derive(Debug)]
pub enum Unanswered {
    /// The module is still with the TypeScript bot, or Redis can't say.
    NotTakenOver,
    /// Nothing was done: the bot isn't running.
    NoBot,
    /// The bot took it, and may still do it.
    TooSlow,
    /// The bot couldn't do it, for this reason.
    Failed(String),
    Redis(RedisError),
}

impl From<RedisError> for Unanswered {
    fn from(error: RedisError) -> Self {
        Self::Redis(error)
    }
}

/// Asks the bot to do `name` of its `module`, and waits for what it answers.
pub async fn ask(
    engine: &AEngine,
    module: &str,
    name: &str,
    guild_id: &str,
    body: Value,
    longest: Duration,
) -> Result<Value, Unanswered> {
    let Some(mut redis) = shared_redis(engine) else {
        return Err(Unanswered::NotTakenOver);
    };
    // As both bots do, when the list can't be read: the TypeScript one has everything.
    let is_taken_over: RedisResult<bool> = redis.sismember(taken_over(), module).await;
    let is_taken_over = is_taken_over.inspect_err(|error| {
        tracing::warn!(%error, "partage des deux bots illisible");
    });
    if !is_taken_over.unwrap_or(false) {
        return Err(Unanswered::NotTakenOver);
    }
    let wait = i64::try_from(longest.as_millis()).unwrap_or(i64::MAX);
    let asked = AskedOfBot {
        id: Uuid::now_v7().to_string(),
        module: module.to_string(),
        name: name.to_string(),
        guild_id: guild_id.to_string(),
        body,
        until: Utc::now().timestamp_millis().saturating_add(wait),
    };
    let written = serde_json::json!(asked).to_string();
    let list = waiting_list();
    let _: () = pipe()
        .atomic()
        .lpush(&list, &written)
        .expire(&list, LIST_KEPT_SECONDS)
        .query_async(&mut redis)
        .await?;

    let answered = tokio::time::timeout(longest, answer(&mut redis, &asked.id)).await;
    if let Ok(answered) = answered {
        return answered;
    }
    let left: usize = redis.lrem(&list, 1, &written).await?;
    Err(if left > 0 {
        Unanswered::NoBot
    } else {
        Unanswered::TooSlow
    })
}

async fn answer(redis: &mut ConnectionManager, id: &str) -> Result<Value, Unanswered> {
    loop {
        let written: Option<String> = redis.get_del(answer_to(id)).await?;
        if let Some(written) = written {
            let answered: Result<Value, String> = serde_json::from_str(&written)
                .unwrap_or_else(|error| Err(format!("réponse illisible : {error}")));
            return answered.map_err(Unanswered::Failed);
        }
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
}

/// The next thing asked, `None` when nothing comes for a second. `redis` must be a
/// connection of its own: the others would wait behind it.
pub async fn next(redis: &mut ConnectionManager) -> RedisResult<Option<AskedOfBot>> {
    let taken: Option<[String; 2]> = redis.brpop(waiting_list(), LISTENING_SECONDS).await?;
    let Some([_, written]) = taken else {
        return Ok(None);
    };
    let asked = serde_json::from_str(&written);
    Ok(asked
        .inspect_err(|error| tracing::warn!(%error, "demande au bot illisible"))
        .ok())
}

pub async fn give_answer(engine: &AEngine, id: &str, answered: Result<Value, String>) {
    let Some(mut redis) = shared_redis(engine) else {
        return;
    };
    let written = serde_json::json!(answered).to_string();
    let kept: RedisResult<()> = redis.set_ex(answer_to(id), written, KEPT_SECONDS).await;
    if let Err(error) = kept {
        tracing::warn!(%error, "réponse du bot non remise");
    }
}
