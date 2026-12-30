//! What is still open: turns wait up to six hours for an answer, a mass mention is measured
//! for one. The bot starts again in less time than that, and Discord then tells it what
//! happened meanwhile: Redis keeps all this in between.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::{prelude::*, tokio::sync::OnceCell};

use super::{
    mass_pings::{Ping, Pings},
    turns::Turns,
};
use crate::ANALYTICS;
use base_redis::shared_with_bot::{forget_key, keep_text, kept_as};
use base_settings::SETTINGS;
use discord_shared::owner;

/// As long as the session: past it, Discord doesn't say what happened.
const KEPT_SECONDS: u64 = 120;

#[derive(Deserialize, Serialize)]
pub(super) struct Memory {
    pub turns: Turns,
    pub pings: Pings,
    /// When the bot began to follow the servers, in milliseconds.
    since: i64,
    /// Which time the bot had the module: see [`owner::times_taken`].
    #[serde(skip)]
    taken: u32,
}

impl Memory {
    fn starting() -> Self {
        Self {
            turns: Turns::default(),
            pings: Pings::default(),
            since: Utc::now().timestamp_millis(),
            taken: owner::times_taken(ANALYTICS),
        }
    }

    pub fn add_ping(&mut self, guild: u64, ping: Ping) {
        self.pings.add(guild, ping, self.since);
    }
}

static MEMORY: LazyLock<Mutex<Memory>> = LazyLock::new(|| Mutex::new(Memory::starting()));
static IS_TAKEN_UP: OnceCell<()> = OnceCell::const_new();

fn key() -> String {
    format!("conversations-followed:{}", SETTINGS.discord_client_id)
}

/// Without what the TypeScript bot may have followed since.
fn memory() -> MutexGuard<'static, Memory> {
    let mut memory = MEMORY.lock().unwrap_or_else(PoisonError::into_inner);
    if memory.taken != owner::times_taken(ANALYTICS) {
        *memory = Memory::starting();
    }
    memory
}

/// Does `change` in one go, on what the last start left if it is the first time.
pub(super) async fn change<T>(engine: &AEngine, change: impl FnOnce(&mut Memory) -> T) -> T {
    IS_TAKEN_UP.get_or_init(|| take_up(engine)).await;
    change(&mut memory())
}

async fn take_up(engine: &AEngine) {
    let key = key();
    let Some(mut kept) = kept_as::<Memory>(engine, &key).await else {
        return;
    };
    forget_key(engine, &key).await;
    kept.taken = owner::times_taken(ANALYTICS);
    *memory() = kept;
}

/// To call when the bot stops, once nothing happens any more.
pub async fn keep_for_next_start(engine: &AEngine) {
    // Never used, what is in Redis is still to be taken up.
    if !IS_TAKEN_UP.initialized() || !owner::has(ANALYTICS) {
        return;
    }
    let kept = serde_json::to_string(&*memory());
    match kept {
        Ok(kept) => keep_text(engine, &key(), &kept, KEPT_SECONDS).await,
        Err(error) => tracing::warn!(%error, "conversations en cours non gardées"),
    }
}
