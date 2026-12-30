//! What the members talk about. The model reads an exchange, not a message: the messages
//! of a channel are put together, eight at most, until it falls silent.
// Bot: aegisProcessor.ts, `classifyTopics`, `collectTopic`; aegisSignals.ts, `TopicWindows`.
use std::{
    mem,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use runique::{
    chrono::DateTime,
    prelude::{AEngine, Duration, HashMap, Utc, tokio, tracing},
};

use super::{MOST_KEPT, remembered::Remembered};
use crate::aegis::{
    api::{self, Unscored},
    queue::{Job, Purpose},
    statistics,
    text::{fingerprint, parts},
};
use base_writing::sent_values::{cut_text, length};

const MOST_MESSAGES: usize = 8;
/// The model reads no more.
const LONGEST: usize = 450;
const SILENCE_MS: i64 = 5 * 60_000;
const LOOKS_EVERY: Duration = Duration::from_secs(60);
/// How long the topics are left once AegisAI couldn't tell one.
const PAUSE: Duration = Duration::from_secs(60);

struct Said {
    author_id: String,
    text: String,
    at: i64,
    /// When it came here, which tells the silence.
    seen: i64,
}

/// Where the exchange is held, and the channel it counts for. The old messages have
/// exchanges of their own.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Place {
    guild_id: String,
    channel_id: String,
    counted_in: String,
    is_past: bool,
}

type Exchange = (Place, Vec<Said>);

static OPEN: LazyLock<Mutex<HashMap<Place, Vec<Said>>>> = LazyLock::new(Mutex::default);
static KNOWN: LazyLock<Mutex<Remembered<Vec<String>>>> =
    LazyLock::new(|| Mutex::new(Remembered::new(MOST_KEPT, None)));
static PAUSED_AT: Mutex<Option<Instant>> = Mutex::new(None);

fn open() -> MutexGuard<'static, HashMap<Place, Vec<Said>>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_paused() -> bool {
    let paused = PAUSED_AT.lock().unwrap_or_else(PoisonError::into_inner);
    paused.is_some_and(|since| since.elapsed() < PAUSE)
}

/// The topics of a text; `None` when AegisAI doesn't tell.
async fn topics_of(text: &str) -> Option<Vec<String>> {
    let name = fingerprint(text);
    let known = {
        let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        known.recall(&name)
    };
    if known.is_some() {
        return known;
    }
    if is_paused() {
        return None;
    }
    let first = parts(text).first().copied().unwrap_or(text);
    match api::topics_of(first).await {
        Ok(topics) => {
            let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
            known.keep(name, topics.clone());
            Some(topics)
        }
        Err(why) => {
            let mut paused = PAUSED_AT.lock().unwrap_or_else(PoisonError::into_inner);
            *paused = Some(Instant::now());
            if matches!(why, Unscored::Failed(_)) {
                tracing::warn!(%why, "sujets AegisAI indisponibles");
            }
            None
        }
    }
}

/// Adds the message to the exchange of its channel.
pub fn follow(engine: &AEngine, job: &Job) {
    let place = Place {
        guild_id: job.guild_id.clone(),
        channel_id: job.channel_id.clone(),
        counted_in: job.counted_in.clone(),
        is_past: job.purpose == Purpose::Past,
    };
    let said = Said {
        author_id: job.author_id.clone(),
        text: cut_text(&job.text, LONGEST).to_string(),
        at: job.at,
        seen: Utc::now().timestamp_millis(),
    };
    for exchange in add(place, said) {
        tokio::spawn(count(engine.clone(), exchange));
    }
}

/// Gives the exchanges that end there.
fn add(place: Place, said: Said) -> Vec<Exchange> {
    let mut ended = Vec::new();
    let mut open = open();
    let exchange = open.entry(place.clone()).or_default();
    let size: usize = exchange.iter().map(|said| length(&said.text)).sum();
    let is_other = exchange.last().is_some_and(|last| {
        (said.at - last.at).abs() > SILENCE_MS || size + length(&said.text) > LONGEST
    });
    if is_other {
        ended.push((place.clone(), mem::take(exchange)));
    }
    exchange.push(said);
    if exchange.len() >= MOST_MESSAGES
        && let Some(full) = open.remove(&place)
    {
        ended.push((place, full));
    }
    ended
}

/// Ends the exchanges of the channels that fell silent.
pub async fn keep_closing(engine: AEngine) {
    loop {
        tokio::time::sleep(LOOKS_EVERY).await;
        let now = Utc::now().timestamp_millis();
        let silent: Vec<Exchange> = open()
            .extract_if(|_, said| said.last().is_none_or(|last| now - last.seen > SILENCE_MS))
            .collect();
        for exchange in silent {
            tokio::spawn(count(engine.clone(), exchange));
        }
    }
}

async fn count(engine: AEngine, (place, mut said): Exchange) {
    // The old messages are read from the last to the first.
    said.sort_by_key(|said| said.at);
    let Some(first) = said.first().and_then(|said| moment(said.at)) else {
        return;
    };
    let Some(topics) = topics_of(&written(&said)).await else {
        return;
    };
    let channel = (place.guild_id.as_str(), place.counted_in.as_str());
    statistics::add_topics(&engine, channel, first, &topics, said.len());
}

fn moment(millis: i64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp_millis(millis)
}

/// Who speaks becomes A, B, C, in the order they came in.
fn written(said: &[Said]) -> String {
    let mut speakers: Vec<&str> = Vec::new();
    let lines = said.iter().map(|said| {
        let author = said.author_id.as_str();
        let place = speakers.iter().position(|known| *known == author);
        let place = place.unwrap_or_else(|| {
            speakers.push(author);
            speakers.len() - 1
        });
        let letter = u8::try_from(place).map_or('?', |place| char::from(b'A' + place));
        format!("{letter}: {}", said.text)
    });
    lines.collect::<Vec<_>>().join("\n")
}
