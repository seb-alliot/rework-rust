//! Reading the ranking of another bot, page after page. A large one takes a minute or
//! two: it goes on aside, and who asks comes back until it is done.
use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use reqwest::{
    Client,
    header::{ACCEPT, AUTHORIZATION, RETRY_AFTER},
    redirect::Policy,
};
use runique::prelude::serde_json::{self, Value};
use runique::prelude::*;

use super::sources::{ExternalMember, Source, Unreadable};
use base_writing::sent_values::number_in;

const PATIENCE: Duration = Duration::from_secs(15);
const TRIES: usize = 3;
/// 200,000 members at MEE6: beyond, the source goes round in circles.
const MOST_PAGES: usize = 200;
const BETWEEN_PAGES: Duration = Duration::from_millis(250);
/// Tatsu answers sixty times a minute.
const TATSU_PAUSE: Duration = Duration::from_secs(1);
/// The longest wait a source may ask for, in seconds, and the usual one.
const LONGEST_WAIT: f64 = 10.0;
const USUAL_WAIT: f64 = 2.0;
/// Enough to look at the report, then import without reading the source again.
const KEPT: Duration = Duration::from_secs(15 * 60);

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .user_agent("Kotbo level import")
        .timeout(PATIENCE)
        // The key of the server must not follow to another address.
        .redirect(Policy::none())
        .build()
        .expect("the HTTP client can be built")
});

enum State {
    /// How many members are read.
    Reading(usize),
    Read(Arc<[ExternalMember]>),
    Failed(Unreadable),
}

struct Job {
    started_at: Instant,
    state: State,
}

type Key = (&'static str, String);

static JOBS: LazyLock<Mutex<HashMap<Key, Job>>> = LazyLock::new(Mutex::default);

fn jobs() -> MutexGuard<'static, HashMap<Key, Job>> {
    let mut jobs = JOBS.lock().unwrap_or_else(PoisonError::into_inner);
    jobs.retain(|_, job| job.started_at.elapsed() <= KEPT);
    jobs
}

/// Where the reading of a ranking is.
pub enum Progress {
    Reading(usize),
    Read(Arc<[ExternalMember]>),
}

/// Starts reading the ranking of the server, or tells where it is. A failure is told
/// once: the next call reads again.
pub fn progress(source: Source, guild_id: &str, api_key: &str) -> Result<Progress, Unreadable> {
    let key = (source.name(), guild_id.to_string());
    let mut jobs = jobs();
    let known = jobs.get(&key).map(|job| match &job.state {
        State::Reading(count) => Ok(Progress::Reading(*count)),
        State::Read(members) => Ok(Progress::Read(members.clone())),
        State::Failed(why) => Err(*why),
    });
    if let Some(known) = known {
        if known.is_err() {
            jobs.remove(&key);
        }
        return known;
    }
    if source == Source::Tatsu && !is_key(api_key) {
        return Err(Unreadable::KeyNeeded);
    }
    let started_at = Instant::now();
    let state = State::Reading(0);
    jobs.insert(key.clone(), Job { started_at, state });
    // The key lives in this reading alone: neither logged nor kept.
    let api_key = (source == Source::Tatsu).then(|| api_key.to_string());
    tokio::spawn(async move {
        let read = read_all(source, &key, started_at, api_key.as_deref()).await;
        let state = read.map_or_else(State::Failed, |members| State::Read(members.into()));
        tell(&key, started_at, state);
    });
    Ok(Progress::Reading(0))
}

/// The ranking just imported isn't to be used again.
pub fn forget(source: Source, guild_id: &str) {
    jobs().remove(&(source.name(), guild_id.to_string()));
}

/// Unless the job was forgotten meanwhile, or another one took its place.
fn tell(key: &Key, started_at: Instant, state: State) {
    if let Some(job) = jobs()
        .get_mut(key)
        .filter(|job| job.started_at == started_at)
    {
        job.state = state;
    }
}

/// It goes into a header: nothing else gets through.
fn is_key(key: &str) -> bool {
    let is_part = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-');
    (8..=200).contains(&key.len()) && key.bytes().all(is_part)
}

/// Every member of the ranking, once each.
async fn read_all(
    source: Source,
    key: &Key,
    started_at: Instant,
    api_key: Option<&str>,
) -> Result<Vec<ExternalMember>, Unreadable> {
    let mut members: Vec<ExternalMember> = Vec::new();
    let mut known: HashSet<String> = HashSet::new();
    let mut last_page = MOST_PAGES;
    let mut lines = 0;
    let mut page = 0;
    while page < last_page {
        if page > 0 {
            tokio::time::sleep(BETWEEN_PAGES).await;
        }
        let address = source.address(&key.1, page, lines);
        let read = source.page_in(&ask(&address, api_key).await?)?;
        if page == 0
            && let Some(count) = read.count
        {
            last_page = count.clamp(0.0, MOST_PAGES as f64).ceil() as usize;
        }
        for member in read.members {
            if known.insert(member.user_id.clone()) {
                members.push(member);
            }
        }
        tell(key, started_at, State::Reading(members.len()));
        if read.is_last {
            break;
        }
        lines += read.lines;
        if source == Source::Tatsu {
            tokio::time::sleep(TATSU_PAUSE).await;
        }
        page += 1;
    }
    Ok(members)
}

async fn ask(address: &str, api_key: Option<&str>) -> Result<Value, Unreadable> {
    for _ in 0..TRIES {
        let mut request = HTTP.get(address).header(ACCEPT, "application/json");
        if let Some(api_key) = api_key {
            request = request.header(AUTHORIZATION, api_key);
        }
        let answer = request.send().await.map_err(|_| Unreadable::NoAnswer)?;
        match answer.status().as_u16() {
            429 => {
                let asked = answer.headers().get(RETRY_AFTER);
                let asked = asked.and_then(|wait| number_in(wait.to_str().ok()?));
                let wait = asked.filter(|wait| *wait > 0.0).unwrap_or(USUAL_WAIT);
                tokio::time::sleep(Duration::from_secs_f64(wait.min(LONGEST_WAIT))).await;
            }
            401 | 403 => return Err(Unreadable::Private),
            404 => return Err(Unreadable::NoRanking),
            200..=299 => {
                let body = answer.bytes().await.map_err(|_| Unreadable::NotJson)?;
                return serde_json::from_slice(&body).map_err(|_| Unreadable::NotJson);
            }
            300..=399 => return Err(Unreadable::NoAnswer),
            code => return Err(Unreadable::Refused(code)),
        }
    }
    Err(Unreadable::TooManyRequests)
}
