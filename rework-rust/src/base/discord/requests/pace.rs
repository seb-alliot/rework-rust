//! The pace Discord sets, as each of its answers tells it: how many questions are left,
//! and when there will be some again. Nothing is written here of its limits: they differ
//! from one address to the next and change. The bot asks with the same token, and what
//! Discord counts includes its questions.
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, PoisonError},
    time::{Duration, Instant},
};

use reqwest::{
    Response, StatusCode,
    header::{HeaderMap, RETRY_AFTER},
};
use runique::prelude::tokio::{self, time::sleep};

use crate::DiscordError;

/// Added to what Discord says, for the work nobody waits for.
const MARGIN: Duration = Duration::from_secs(1);
/// Longer than any wait Discord asks for between two reads: a wrong header doesn't
/// hold a task for ever.
const LONGEST_WAIT: f64 = 3600.0;
/// The addresses whose limit is remembered: past it, some hold a word that varies.
const MOST_ROUTES: usize = 1000;

tokio::task_local! {
    /// Set around the work nobody waits for.
    static PATIENT: ();
}

#[derive(Clone, Copy, Default)]
struct Closed {
    /// Discord refused a question until then.
    refused_until: Option<Instant>,
    /// The last question allowed was asked: those before then may be refused.
    spent_until: Option<Instant>,
}

#[derive(Default)]
struct Paces {
    /// The limit each address counts in, as Discord names it: several share one.
    buckets: HashMap<String, String>,
    closed: HashMap<String, Closed>,
    /// The limit of the bot as a whole was reached.
    all_refused_until: Option<Instant>,
}

static PACES: LazyLock<Mutex<Paces>> = LazyLock::new(Mutex::default);

/// `path` without its identifiers, then the server or the channel it is about: Discord
/// counts each of them apart.
fn route_of(path: &str) -> (String, &str) {
    let path = path.split('?').next().unwrap_or(path);
    let mut about = "";
    let mut route = String::with_capacity(path.len());
    let mut before = "";
    for (place, part) in path.trim_start_matches('/').split('/').enumerate() {
        let is_id = part.len() >= 15 && part.bytes().all(|byte| byte.is_ascii_digit());
        if place == 1 && matches!(before, "guilds" | "channels" | "webhooks") {
            about = part;
        }
        route.push('/');
        route.push_str(if is_id { ":id" } else { part });
        before = part;
    }
    (route, about)
}

impl Paces {
    /// The limit `path` counts in.
    fn limit_of(&self, path: &str) -> String {
        let (route, about) = route_of(path);
        let bucket = self.buckets.get(&route).unwrap_or(&route);
        format!("{bucket} {about}")
    }

    /// How long `path` stays closed; `is_patient`, also while Discord only might refuse.
    fn wait(&self, path: &str, is_patient: bool) -> Option<Duration> {
        let closed = self.closed.get(&self.limit_of(path)).copied();
        let closed = closed.unwrap_or_default();
        let until = closed.refused_until.max(self.all_refused_until);
        let until = if is_patient {
            until.max(closed.spent_until)
        } else {
            until
        };
        until?.checked_duration_since(Instant::now())
    }

    fn learn(&mut self, path: &str, status: StatusCode, headers: &HeaderMap) {
        let now = Instant::now();
        let (route, _) = route_of(path);
        if let Some(bucket) = text(headers, "x-ratelimit-bucket")
            && self.buckets.get(&route).map(String::as_str) != Some(bucket)
            && self.buckets.len() < MOST_ROUTES
        {
            self.buckets.insert(route, bucket.to_owned());
        }
        let after = |name: &str| Some(now + seconds(headers, name)?);
        if status == StatusCode::TOO_MANY_REQUESTS {
            let until = after(RETRY_AFTER.as_str());
            if headers.contains_key("x-ratelimit-global") {
                self.all_refused_until = until;
            } else {
                self.close(path, |closed| closed.refused_until = until);
            }
        } else if text(headers, "x-ratelimit-remaining") == Some("0") {
            let until = after("x-ratelimit-reset-after");
            self.close(path, |closed| closed.spent_until = until);
        }
    }

    fn close(&mut self, path: &str, write: impl FnOnce(&mut Closed)) {
        let now = Instant::now();
        self.closed.retain(|_, closed| {
            let until = closed.refused_until.max(closed.spent_until);
            until.is_some_and(|until| until > now)
        });
        write(self.closed.entry(self.limit_of(path)).or_default());
    }
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

/// The wait the header `name` tells, in seconds with decimals.
pub(super) fn seconds(headers: &HeaderMap, name: &str) -> Option<Duration> {
    let seconds: f64 = text(headers, name)?.parse().ok()?;
    let is_wait = seconds.is_finite() && seconds >= 0.0;
    is_wait.then(|| Duration::from_secs_f64(seconds.min(LONGEST_WAIT)))
}

/// Does `work` at the pace of Discord, however long it takes: for what nobody waits for.
pub async fn patiently<F: Future>(work: F) -> F::Output {
    PATIENT.scope((), work).await
}

/// Waits until `path` may be asked. Somebody who waits for the answer isn't held more
/// than `longest`: they are told at once that Discord would refuse.
pub(super) async fn wait_turn(path: &str, longest: Duration) -> Result<(), DiscordError> {
    let is_patient = PATIENT.try_with(|()| ()).is_ok();
    let wait = || {
        let paces = PACES.lock().unwrap_or_else(PoisonError::into_inner);
        paces.wait(path, is_patient)
    };
    while let Some(wait) = wait() {
        if is_patient {
            sleep(wait + MARGIN).await;
        } else if wait <= longest {
            sleep(wait).await;
        } else {
            let why = format!("limite de Discord, encore {} s", wait.as_secs());
            return Err(DiscordError::Unavailable(why));
        }
    }
    Ok(())
}

/// Remembers what Discord says of its limits in the answer it gave at `path`.
pub(super) fn learn(path: &str, response: &Response) {
    PACES.lock().unwrap_or_else(PoisonError::into_inner).learn(
        path,
        response.status(),
        response.headers(),
    );
}
