//! The long tasks of a server, which go through its members one at a time: one
//! of a kind at once, and how far it is, for the pages that follow it.
//!
//! What is written here is copied in Redis, where the bot reads it before it
//! starts the same from a command.
use std::sync::{Mutex, PoisonError};

use runique::prelude::{serde_json::json, *};

use base_redis::shared_with_bot::{forget_key, keep, kept_as};

/// How often a task that can't count what it does tells that it goes on.
const TOLD_AGAIN: Duration = Duration::from_secs(60);

/// A task that stops telling where it is is over: its server went down.
const SECONDS_KEPT: u64 = 5 * 60;

/// How far each task is, by its key.
static UNDER_WAY: LazyLock<Mutex<HashMap<String, Progress>>> = LazyLock::new(Mutex::default);

fn under_way() -> std::sync::MutexGuard<'static, HashMap<String, Progress>> {
    UNDER_WAY.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Progress {
    /// What is being done, in the bot's word.
    #[serde(rename = "type")]
    pub kind: String,
    pub processed: usize,
    /// 0 while it is being prepared.
    pub total: usize,
}

/// Outside `guild:{id}:`, which every write of the dashboard empties.
fn key_of(family: &str, guild_id: &str) -> String {
    format!("server-task:{family}:{guild_id}")
}

/// How far the task of the server is, wherever it was started.
pub async fn progress(engine: &AEngine, family: &str, guild_id: &str) -> Option<Progress> {
    let key = key_of(family, guild_id);
    let here = under_way().get(&key).cloned();
    match here {
        Some(progress) => Some(progress),
        None => kept_as(engine, &key).await,
    }
}

/// A task this program does; over when dropped.
pub struct Task {
    engine: AEngine,
    key: String,
    progress: Progress,
    /// Whether what Redis holds is this one's, to forget once it is over.
    is_copied: bool,
}

impl Task {
    /// Starts one of a `family` where no two run at once; else tells how far the
    /// other one is.
    pub async fn start(
        engine: &AEngine,
        family: &str,
        guild_id: &str,
        kind: &str,
    ) -> Result<Self, Progress> {
        let key = key_of(family, guild_id);
        let progress = Progress {
            kind: kind.to_string(),
            processed: 0,
            total: 0,
        };
        // Taken before anything is awaited: two clicks could both pass.
        {
            let mut under_way = under_way();
            if let Some(other) = under_way.get(&key) {
                return Err(other.clone());
            }
            under_way.insert(key.clone(), progress.clone());
        }
        let mut task = Self {
            engine: engine.clone(),
            key,
            progress,
            is_copied: false,
        };
        if let Some(other) = kept_as::<Progress>(engine, &task.key).await {
            return Err(other);
        }
        task.copy().await;
        Ok(task)
    }

    async fn copy(&mut self) {
        self.is_copied = true;
        let progress = json!(self.progress);
        keep(&self.engine, &self.key, &progress, SECONDS_KEPT).await;
    }

    /// Tells how far it is.
    pub async fn advance(&mut self, processed: usize, total: usize) {
        self.progress.processed = processed;
        self.progress.total = total;
        under_way().insert(self.key.clone(), self.progress.clone());
        self.copy().await;
    }

    /// Does `work`, which doesn't tell how far it is, then ends the task.
    pub async fn during<T>(mut self, work: impl Future<Output = T>) -> T {
        let mut work = std::pin::pin!(work);
        let done = loop {
            match tokio::time::timeout(TOLD_AGAIN, work.as_mut()).await {
                Ok(done) => break done,
                Err(_) => self.copy().await,
            }
        };
        self.end().await;
        done
    }

    /// Ends it; the next one may start as soon as this returns. One that is
    /// dropped ends too, a moment later for the bot.
    pub async fn end(mut self) {
        self.is_copied = false;
        forget_key(&self.engine, &self.key).await;
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        under_way().remove(&self.key);
        if self.is_copied {
            let (engine, key) = (self.engine.clone(), self.key.clone());
            tokio::spawn(async move { forget_key(&engine, &key).await });
        }
    }
}
