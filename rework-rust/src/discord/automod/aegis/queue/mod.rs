//! What waits to be scored. Each message costs a call to an API that only takes so many:
//! none is scored while its event is handled, they come in here and go out in order.
//!
//! In Redis, for a restart to lose nothing; in memory without it.
// Bot: aegisQueue.ts.
mod kept;
mod pace;

use std::{
    collections::VecDeque,
    sync::{
        Mutex, MutexGuard, Once, PoisonError,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
};

use runique::{
    prelude::{
        AEngine, Deserialize, Duration, LazyLock, Serialize, Utc,
        serde_json::{Value, json},
        tokio, tracing,
    },
    tokio::sync::Notify,
};

use super::{api::positive, processing, scoring::topics, statistics};
use base_redis::connection::shared_redis;

/// Past it, nothing comes in any more.
static MOST_WAITING: LazyLock<usize> =
    LazyLock::new(|| usize::try_from(positive("AEGISAI_QUEUE_MAX", 5000)).unwrap_or(5000));
/// Past this age, a score doesn't let the bot act alone any more.
static STALE_MS: LazyLock<i64> =
    LazyLock::new(|| positive("AEGISAI_STALE_MS", 120_000).cast_signed());

const TRIES: usize = 2;
const BETWEEN_TRIES: Duration = Duration::from_secs(2);
/// Between two looks at Redis when nothing is said to have come.
const LOOKS_EVERY: Duration = Duration::from_secs(1);
/// How long those under way are waited for when the bot stops. Cut, they are taken up at
/// the next start.
const LAST_WAIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Source {
    Message,
    Edit,
    Nickname,
}

impl Source {
    /// As a detection keeps it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Message => "MESSAGE",
            Self::Edit => "EDIT",
            Self::Nickname => "NICKNAME",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum Purpose {
    /// Just written: it may be acted on.
    Live,
    /// An older message, only counted, on its own day.
    Past,
    /// An older message AegisAI learns from: nothing else is done of it.
    Training,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Job {
    pub source: Source,
    pub purpose: Purpose,
    pub guild_id: String,
    /// The thread itself for a message in one; empty for a nickname.
    pub channel_id: String,
    /// Where it counts: the channel a thread was opened in.
    pub counted_in: String,
    pub message_id: Option<String>,
    pub author_id: String,
    pub text: String,
    /// What a detection would keep of it.
    pub excerpt: String,
    pub target_id: Option<String>,
    /// An administrator, or a role or a channel left alone: the staff decides.
    pub is_exempt: bool,
    /// Whether the server lets it be counted.
    pub is_counted: bool,
    /// When it was written, in milliseconds.
    pub at: i64,
}

impl Job {
    /// Scored too late to remove the message without losing the channel.
    pub fn is_late(&self) -> bool {
        Utc::now().timestamp_millis() - self.at > *STALE_MS
    }
}

/// A job, with what Redis keeps of it until it is done.
struct Taken {
    job: Job,
    kept: Option<String>,
}

static MEMORY: LazyLock<Mutex<VecDeque<Job>>> = LazyLock::new(Mutex::default);
/// How many wait in Redis, as last known.
static IN_REDIS: AtomicUsize = AtomicUsize::new(0);
static UNDER_WAY: AtomicUsize = AtomicUsize::new(0);
static PROCESSED: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
static DROPPED: AtomicU64 = AtomicU64::new(0);
static IS_STARTED: AtomicBool = AtomicBool::new(false);
static IS_STOPPING: AtomicBool = AtomicBool::new(false);
/// A job came, or one ended.
static MOVED: Notify = Notify::const_new();

fn memory() -> MutexGuard<'static, VecDeque<Job>> {
    MEMORY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How many wait.
pub fn depth() -> usize {
    IN_REDIS.load(Ordering::Relaxed) + memory().len()
}

/// Starts what empties the queue, once for all.
pub fn start(engine: &AEngine) {
    static STARTED: Once = Once::new();

    STARTED.call_once(|| {
        IS_STARTED.store(true, Ordering::Relaxed);
        tokio::spawn(empty(engine.clone()));
        tokio::spawn(pace::follow());
        tokio::spawn(topics::keep_closing(engine.clone()));
    });
}

/// `false` when the queue is full.
pub async fn add(engine: &AEngine, job: Job) -> bool {
    start(engine);
    if depth() >= *MOST_WAITING {
        DROPPED.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    if kept::add(engine, &job).await {
        IN_REDIS.fetch_add(1, Ordering::Relaxed);
    } else {
        memory().push_back(job);
    }
    MOVED.notify_one();
    true
}

async fn empty(engine: AEngine) {
    kept::put_back(&engine).await;
    while !IS_STOPPING.load(Ordering::Relaxed) {
        while UNDER_WAY.load(Ordering::Relaxed) < pace::places() {
            let Some(taken) = next(&engine).await else {
                break;
            };
            UNDER_WAY.fetch_add(1, Ordering::Relaxed);
            tokio::spawn(do_and_leave(engine.clone(), taken));
        }
        let _ = tokio::time::timeout(LOOKS_EVERY, MOVED.notified()).await;
        if let Some(waiting) = kept::count(&engine).await {
            IN_REDIS.store(waiting, Ordering::Relaxed);
        }
    }
}

async fn next(engine: &AEngine) -> Option<Taken> {
    if IS_STOPPING.load(Ordering::Relaxed) {
        return None;
    }
    let in_memory = memory().pop_front();
    if let Some(job) = in_memory {
        return Some(Taken { job, kept: None });
    }
    let (job, kept) = kept::take(engine).await?;
    // Counted down at once: many may leave before Redis is asked how many are left. Only
    // this task lowers the count: it can't go under zero in between.
    if IN_REDIS.load(Ordering::Relaxed) > 0 {
        IN_REDIS.fetch_sub(1, Ordering::Relaxed);
    }
    let kept = Some(kept);
    Some(Taken { job, kept })
}

/// In a task of its own: whatever happens to it, its place is given back.
async fn do_and_leave(engine: AEngine, taken: Taken) {
    let Taken { job, kept } = taken;
    let done = tokio::spawn({
        let engine = engine.clone();
        async move { do_it(&engine, &job).await }
    });
    let is_done = done.await.unwrap_or_else(|error| {
        tracing::error!(%error, "analyse AegisAI interrompue");
        false
    });
    let counter = if is_done { &PROCESSED } else { &FAILED };
    counter.fetch_add(1, Ordering::Relaxed);
    if let Some(kept) = kept {
        kept::forget(&engine, &kept).await;
    }
    UNDER_WAY.fetch_sub(1, Ordering::Relaxed);
    MOVED.notify_one();
}

async fn do_it(engine: &AEngine, job: &Job) -> bool {
    for attempt in 1..=TRIES {
        let Err(why) = processing::process(engine, job).await else {
            return true;
        };
        let guild_id = job.guild_id.as_str();
        tracing::warn!(%why, guild_id, attempt, "analyse AegisAI en échec");
        if attempt < TRIES {
            tokio::time::sleep(BETWEEN_TRIES).await;
        }
    }
    false
}

/// As the pages show it.
pub fn state(engine: &AEngine) -> Value {
    let backend = if !IS_STARTED.load(Ordering::Relaxed) {
        "stopped"
    } else if shared_redis(engine).is_some() {
        "redis"
    } else {
        "memory"
    };
    json!({
        "backend": backend,
        "depth": depth(),
        "active": UNDER_WAY.load(Ordering::Relaxed),
        "concurrency": pace::places(),
        "processed": PROCESSED.load(Ordering::Relaxed),
        "failed": FAILED.load(Ordering::Relaxed),
        "dropped": DROPPED.load(Ordering::Relaxed),
    })
}

/// Nothing starts any more; what was counted is written once the last ones ended.
pub async fn stop(engine: &AEngine) {
    IS_STOPPING.store(true, Ordering::Relaxed);
    let ended = async {
        while UNDER_WAY.load(Ordering::Relaxed) > 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    if tokio::time::timeout(LAST_WAIT, ended).await.is_err() {
        tracing::info!("analyses AegisAI reprises au prochain démarrage");
    }
    statistics::write_before_stop(&engine.db).await;
}
