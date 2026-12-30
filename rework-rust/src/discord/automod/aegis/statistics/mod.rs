//! How the messages are, by hour and channel, by day and member, and by topic: counts, never
//! what was written. They are added up in memory, and written every minute.
//!
//! Who adds something makes sure first that the server lets it be counted.
// Bot: aegisStats.ts.
mod tables;

use std::{
    mem,
    sync::{Mutex, MutexGuard, Once, PoisonError},
};

use runique::{
    chrono::Timelike,
    prelude::*,
    sea_orm::SqlErr,
    tokio::sync::{Mutex as Turn, Notify},
};

use self::tables::{ChannelHour, Counts, MemberDay, TopicDay};
use super::{
    api::{Emotion, Notes},
    queue::Job,
    settings::Settings,
};

const PERIOD: Duration = Duration::from_secs(60);
/// The most lines in one query.
const LINES: usize = 500;
/// Past it, they are written without waiting for the minute.
const MANY: usize = 20_000;
/// The most lines a table keeps while the database is away.
const MOST_KEPT: usize = 200_000;
/// The topic every message sorted counts under, which the others are compared to.
const ALL: &str = "_all";

/// The lines of each table, by their key.
#[derive(Default)]
pub struct Waiting {
    channel_hours: HashMap<(String, NaiveDate, i32, String), ChannelHour>,
    member_days: HashMap<(String, NaiveDate, String), MemberDay>,
    /// By server, day, channel then topic.
    topic_days: HashMap<(String, NaiveDate, String, String), TopicDay>,
}

static WAITING: LazyLock<Mutex<Waiting>> = LazyLock::new(Mutex::default);
static IS_FULL: Notify = Notify::const_new();
/// One writer at a time.
static TURN: Turn<()> = Turn::const_new(());

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn count(engine: &AEngine, add: impl FnOnce(&mut Waiting)) {
    static IS_KEPT_WRITTEN: Once = Once::new();

    IS_KEPT_WRITTEN.call_once(|| {
        tokio::spawn(keep_written(engine.db.clone()));
    });
    let mut waiting = waiting();
    add(&mut waiting);
    let lines = waiting.channel_hours.len() + waiting.member_days.len();
    if lines >= MANY || waiting.topic_days.len() >= MANY {
        IS_FULL.notify_one();
    }
}

/// Counts what was found of a message, on the day it was written.
pub fn add_message(engine: &AEngine, job: &Job, notes: Notes, settings: &Settings) {
    let Some(at) = DateTime::from_timestamp_millis(job.at) else {
        return;
    };
    let felt = notes.emotion.map(|felt| felt.label);
    let of = |emotion: Emotion| i32::from(felt == Some(emotion));
    let points = notes.toxicity.map(|toxicity| toxicity * 100.0);
    let over = |limit: i32| i32::from(points.is_some_and(|points| points >= f64::from(limit)));
    let toxicity_milli = notes.toxicity.unwrap_or(0.0) * 1000.0;
    let day = MemberDay {
        analyzed: i32::from(points.is_some()),
        toxic: over(settings.review_threshold),
        toxicity_milli: toxicity_milli.round() as i32,
        emotion_analyzed: i32::from(felt.is_some()),
        joy: of(Emotion::Joy),
        sad: of(Emotion::Sad),
        anger: of(Emotion::Anger),
        fear: of(Emotion::Fear),
        surprise: of(Emotion::Surprise),
        neutral: of(Emotion::Neutral),
    };
    let severe = over(settings.auto_threshold);
    let hour = i32::try_from(at.hour()).unwrap_or(0);
    let date = at.date_naive();
    let guild_id = job.guild_id.clone();
    let channel_hour = (guild_id.clone(), date, hour, job.counted_in.clone());
    let member_day = (guild_id, date, job.author_id.clone());
    count(engine, |waiting| {
        *waiting.channel_hours.entry(channel_hour).or_default() += ChannelHour { severe, all: day };
        *waiting.member_days.entry(member_day).or_default() += day;
    });
}

/// Counts an exchange of `messages` messages under each of its topics.
pub fn add_topics(
    engine: &AEngine,
    (guild_id, channel_id): (&str, &str),
    at: DateTime<Utc>,
    topics: &[String],
    messages: usize,
) {
    let messages = i32::try_from(messages).unwrap_or(i32::MAX);
    let date = at.date_naive();
    let topics: HashSet<&str> = topics.iter().map(String::as_str).chain([ALL]).collect();
    count(engine, |waiting| {
        for topic in topics {
            let (guild_id, channel_id) = (guild_id.to_string(), channel_id.to_string());
            let key = (guild_id, date, channel_id, topic.to_string());
            *waiting.topic_days.entry(key).or_default() += TopicDay { messages };
        }
    });
}

async fn keep_written(db: ADb) {
    loop {
        // On time, or as soon as too much waits.
        let was_full = tokio::time::timeout(PERIOD, IS_FULL.notified()).await;
        if !write(&db).await && was_full.is_ok() {
            // The database is away: asking it at every message wouldn't bring it back.
            tokio::time::sleep(PERIOD).await;
        }
    }
}

/// Writes all that waits, when the bot stops.
pub async fn write_before_stop(db: &ADb) {
    if !write(db).await {
        write(db).await;
    }
}

/// `false` when something couldn't be: it waits for the next time.
async fn write(db: &ADb) -> bool {
    let _turn = TURN.lock().await;
    let topics = write_table::<TopicDay>(db).await;
    let channels = write_table::<ChannelHour>(db).await;
    let members = write_table::<MemberDay>(db).await;
    topics && channels && members
}

async fn write_table<T: Counts>(db: &ADb) -> bool {
    let mut lines = mem::take(T::lines(&mut waiting())).into_iter();
    loop {
        let part: Vec<(T::Key, T)> = lines.by_ref().take(LINES).collect();
        if part.is_empty() {
            return true;
        }
        let Err(error) = insert(db, &part).await else {
            continue;
        };
        let left = if is_of_a_server_gone(&error) {
            write_one_by_one(db, part).await
        } else {
            tracing::error!(%error, "mesures AegisAI non enregistrées, gardées pour la prochaine fois");
            part
        };
        if !left.is_empty() {
            put_back(left.into_iter().chain(lines));
            return false;
        }
    }
}

/// Erased meanwhile, a server has all the lines written with its own refused. Gives those
/// still to write when the database went away.
async fn write_one_by_one<T: Counts>(db: &ADb, lines: Vec<(T::Key, T)>) -> Vec<(T::Key, T)> {
    let mut lines = lines.into_iter();
    while let Some(line) = lines.next() {
        let line = [line];
        let Err(error) = insert(db, &line).await else {
            continue;
        };
        if !is_of_a_server_gone(&error) {
            return line.into_iter().chain(lines).collect();
        }
    }
    Vec::new()
}

async fn insert<T: Counts>(db: &ADb, lines: &[(T::Key, T)]) -> Result<(), DbErr> {
    let rows = lines.iter().map(|(key, counts)| counts.row(key));
    <T::Row as ActiveModelTrait>::Entity::insert_many(rows)
        .on_conflict(T::on_conflict())
        .exec_without_returning(db)
        .await?;
    Ok(())
}

fn is_of_a_server_gone(error: &DbErr) -> bool {
    matches!(
        error.sql_err(),
        Some(SqlErr::ForeignKeyConstraintViolation(_))
    )
}

/// Adds the lines to what was counted since.
fn put_back<T: Counts>(lines: impl Iterator<Item = (T::Key, T)>) {
    let mut waiting = waiting();
    let there = T::lines(&mut waiting);
    for (key, counts) in lines {
        if there.len() < MOST_KEPT || there.contains_key(&key) {
            *there.entry(key).or_default() += counts;
        }
    }
}
