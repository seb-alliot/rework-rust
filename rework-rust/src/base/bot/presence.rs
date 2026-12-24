//! Whether the TypeScript bot answers, as the requests handed over to it show.
//! Nothing is asked for a page: what isn't known any more is asked aside, once for
//! everyone, and only while a page of the dashboard is open.
use std::sync::{
    Mutex, PoisonError,
    atomic::{AtomicBool, Ordering},
};

use reqwest::Client;
use runique::{
    axum::http::HeaderName,
    prelude::*,
    tokio::{
        sync::Mutex as Turn,
        time::{Instant, sleep},
    },
    translation::t,
};

use super::relay::BOT_API_PORT;

/// Answered by the bot from its memory alone. Any answer will do: a refusal, or its
/// gateway being down, is still the bot answering.
const LIGHTEST_ROUTE: &str = "health/discord";
const PATIENCE: Duration = Duration::from_secs(2);
/// How long what is known holds without another request to the bot.
const FRESH_FOR: Duration = Duration::from_secs(10);
/// A bot said to be silent is one that failed twice, as in `backendHealth.svelte.ts`.
const BEFORE_SECOND_TRY: Duration = Duration::from_millis(300);

/// On every answer of this server while the bot is silent: `bot_state.js` reads it.
const HEADER: HeaderName = HeaderName::from_static("x-kotbo-bot");

static IS_SILENT: AtomicBool = AtomicBool::new(false);
static KNOWN_SINCE: Mutex<Option<Instant>> = Mutex::new(None);
/// One question at a time, whose answer serves those who waited.
static ASKING: Turn<()> = Turn::const_new(());

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .no_proxy()
        .timeout(PATIENCE)
        .build()
        .expect("the HTTP client can be built")
});

/// Whether the bot doesn't answer, as last known.
pub fn is_silent() -> bool {
    IS_SILENT.load(Ordering::Relaxed)
}

/// Whether what is known is too old to be sure of it.
pub fn is_uncertain() -> bool {
    known_since().is_none_or(|since| since.elapsed() > FRESH_FOR)
}

/// What an action that needs the bot is refused with.
pub fn why_refused() -> String {
    t("api.bot_unreachable").into_owned()
}

/// The bot answered a request.
pub(super) fn heard() {
    know(false);
}

/// A request to the bot failed: it is silent if it doesn't answer this either.
pub async fn check_silence() {
    if is_silent() {
        know(true);
    } else {
        ask(1).await;
    }
}

/// Asks the bot, when what is known is too old.
pub async fn refresh() {
    if is_uncertain() {
        ask(if is_silent() { 1 } else { 2 }).await;
    }
}

/// Tells the pages, with whatever they asked, that the bot is silent.
pub async fn tell_pages(mut response: Response) -> Response {
    if is_silent() {
        let said = HeaderValue::from_static("silent");
        response.headers_mut().insert(HEADER, said);
    }
    response
}

/// A request the bot hasn't answered yet. Given up on by who sent it, nothing is
/// known of the bot any more.
pub(super) struct Waiting {
    is_over: bool,
}

impl Waiting {
    pub(super) fn new() -> Self {
        Self { is_over: false }
    }

    pub(super) fn end(mut self) {
        self.is_over = true;
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        if !self.is_over {
            *KNOWN_SINCE.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
    }
}

async fn ask(tries: u32) {
    let asked = Instant::now();
    let _turn = ASKING.lock().await;
    if known_since().is_some_and(|since| since > asked) {
        return;
    }
    let address = format!("http://127.0.0.1:{BOT_API_PORT}/{LIGHTEST_ROUTE}");
    for each in 0..tries {
        if each > 0 {
            sleep(BEFORE_SECOND_TRY).await;
        }
        if HTTP.get(&address).send().await.is_ok() {
            return know(false);
        }
    }
    know(true);
}

fn known_since() -> Option<Instant> {
    *KNOWN_SINCE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn know(silent: bool) {
    *KNOWN_SINCE.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    if IS_SILENT.swap(silent, Ordering::Relaxed) != silent {
        if silent {
            tracing::warn!("le bot ne répond plus");
        } else {
            tracing::info!("le bot répond de nouveau");
        }
    }
}
