//! Writing the panel again after a change: at once, then a second apart at the least. What
//! changes meanwhile is shown by one more writing, never lost.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::{
    prelude::{AEngine, Duration, HashMap, LazyLock, tokio, tracing},
    tokio::{sync::Semaphore, time::sleep},
};

use discord_shared::owner;
use guild_temp_voice::open;

use super::posting;
use crate::AUTO_THREAD;

/// Discord takes five changes in five seconds in a channel.
const SPACING: Duration = Duration::from_secs(1);

/// Written at the same time: a whole server may be redrawn at once.
static PLACES: Semaphore = Semaphore::const_new(16);

/// Whether something changed since the writing began, by channel. One is there only while
/// it is written, and for the second after.
static UNDER_WAY: LazyLock<Mutex<HashMap<String, bool>>> = LazyLock::new(Mutex::default);

fn under_way() -> MutexGuard<'static, HashMap<String, bool>> {
    UNDER_WAY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The writings of one channel, one after the other.
struct Writing {
    channel_id: String,
    is_over: bool,
}

impl Writing {
    /// `None` when someone is at it, who will write once more.
    fn start(channel_id: &str) -> Option<Self> {
        let mut under_way = under_way();
        if let Some(has_changed) = under_way.get_mut(channel_id) {
            *has_changed = true;
            return None;
        }
        under_way.insert(channel_id.to_string(), false);
        Some(Self {
            channel_id: channel_id.to_string(),
            is_over: false,
        })
    }

    async fn write(&self, engine: &AEngine, guild_id: &str) {
        let channel_id = self.channel_id.as_str();
        // Never closed: there is always a place in the end.
        let _place = PLACES.acquire().await;
        // From here on, a change may be missed.
        under_way().insert(channel_id.to_string(), false);
        // Given back meanwhile, the panel is the TypeScript bot's to write.
        if !owner::has(AUTO_THREAD) {
            return;
        }
        if let Err(error) = posting::rewrite(engine, guild_id, channel_id).await {
            tracing::warn!(%error, channel_id, "panneau du salon vocal non mis à jour");
        }
    }

    /// Writes again as long as something changes.
    async fn go_on(mut self, engine: AEngine, guild_id: String) {
        loop {
            sleep(SPACING).await;
            if self.is_done() {
                return;
            }
            self.write(&engine, &guild_id).await;
        }
    }

    fn is_done(&mut self) -> bool {
        let mut under_way = under_way();
        if under_way.get(&self.channel_id) == Some(&true) {
            return false;
        }
        under_way.remove(&self.channel_id);
        self.is_over = true;
        true
    }
}

impl Drop for Writing {
    /// Interrupted, it must not keep the panel as it is for good.
    fn drop(&mut self) {
        if !self.is_over {
            under_way().remove(&self.channel_id);
        }
    }
}

/// To call once something the panel shows has changed. Waits for nothing: the channel is
/// read when the panel is written.
pub fn soon(engine: &AEngine, guild_id: &str, channel_id: &str) {
    let Some(writing) = Writing::start(channel_id) else {
        return;
    };
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        writing.write(&engine, &guild_id).await;
        writing.go_on(engine, guild_id).await;
    });
}

/// Every panel of the server: its language or what its panels look like changed.
pub fn all_of(engine: &AEngine, guild_id: &str) {
    for channel_id in open::ids_of(guild_id) {
        soon(engine, guild_id, &channel_id);
    }
}

/// Runs `posting`, which posts the panel for the first time: what changes before it is
/// there would find nothing to write over, and is shown right after.
pub async fn after_posting(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    posting: impl Future<Output = ()>,
) {
    let writing = Writing::start(channel_id);
    posting.await;
    match writing {
        Some(writing) => {
            tokio::spawn(writing.go_on(engine.clone(), guild_id.to_string()));
        }
        None => soon(engine, guild_id, channel_id),
    }
}
