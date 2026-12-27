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

/// No route of the bot: it answers 404 from its memory alone, or that its instance is
/// blocked, as to anything but a few routes. Whatever the answer, the bot isn't silent.
const LIGHTEST_ROUTE: &str = "api/presence";
/// What the refusals of a blocked instance are named (`apps/bot/src/api/hono/app.ts`).
pub(super) const BLOCKED: &str = "instance_blocked";
const PATIENCE: Duration = Duration::from_secs(2);
/// How long what is known holds without another request to the bot.
const FRESH_FOR: Duration = Duration::from_secs(10);
/// A bot said to be silent is one that failed twice, as in `backendHealth.svelte.ts`.
const BEFORE_SECOND_TRY: Duration = Duration::from_millis(300);

/// On every answer of this server while the bot is silent or blocked: `bot_state.js`
/// reads it.
const HEADER: HeaderName = HeaderName::from_static("x-kotbo-bot");

static IS_SILENT: AtomicBool = AtomicBool::new(false);
/// The instance the bot runs as isn't allowed by Kotbo's administration.
static BLOCK: Mutex<Option<Block>> = Mutex::new(None);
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

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Block {
    code: String,
    pub reason: Option<String>,
}

/// Why the bot refuses everything, as last known; `None` when it doesn't.
pub fn block() -> Option<Block> {
    BLOCK.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Whether the bot refuses everything, as last known.
pub fn is_blocked() -> bool {
    BLOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_some()
}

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

/// The bot answered a request. A blocked one still answers some: only `ask` tells
/// that it no longer is.
pub(super) fn heard() {
    if !is_blocked() {
        know(false);
    }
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

/// Tells the pages, with whatever they asked, that the bot is silent or blocked.
pub async fn tell_pages(mut response: Response) -> Response {
    let trouble = if is_silent() {
        Some("silent")
    } else {
        is_blocked().then_some("blocked")
    };
    if let Some(trouble) = trouble {
        let said = HeaderValue::from_static(trouble);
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
        if let Ok(answer) = HTTP.get(&address).send().await {
            let refusal = answer.json::<Block>().await.unwrap_or_default();
            know_block((refusal.code == BLOCKED).then_some(refusal));
            return know(false);
        }
    }
    know(true);
}

fn known_since() -> Option<Instant> {
    *KNOWN_SINCE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn know_block(block: Option<Block>) {
    let mut known = BLOCK.lock().unwrap_or_else(PoisonError::into_inner);
    match (&*known, &block) {
        (None, Some(_)) => tracing::warn!("l'instance du bot est bloquée"),
        (Some(_), None) => tracing::info!("l'instance du bot n'est plus bloquée"),
        _ => {}
    }
    *known = block;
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
