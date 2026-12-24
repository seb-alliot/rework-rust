//! What the page shows of the tab opened.
use runique::prelude::{serde_json::Value, *};

use super::{Answer, PATH};
use crate::{review::Review, settings::Settings, writes::Tested};
use page_settings_cards::{self as settings_cards, Card, Config};
use pages_core::dashboard::shared::{
    figures::measures::CountedTab,
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct Content {
    pub(super) enabled: bool,
    pub(super) may_edit: bool,
    pub(super) may_review: bool,
    pub(super) configured: bool,
    /// Never asked whether the messages may train the model: turning it on asks.
    pub(super) asks_consent: bool,
    /// `yes`, `no`, or empty while never asked.
    pub(super) consent: &'static str,
    /// `ok`, `open` or `off`.
    pub(super) api_tone: &'static str,
    pub(super) api_label: String,
    /// Empty while it is off.
    pub(super) queue: String,
    pub(super) tabs: Vec<CountedTab>,
    pub(super) sub: &'static str,
    pub(super) settings: Option<Settings>,
    pub(super) review: Option<Review>,
    pub(super) modules: Vec<Card>,
    /// `None` until a sentence is tried.
    pub(super) tested: Option<Tested>,
}

pub(super) enum Shown {
    Settings(Box<Settings>),
    Review(Review),
    Modules(Vec<Card>),
}

pub(super) fn content(
    config: &Config,
    answer: &Answer,
    sub: &'static str,
    shown: Shown,
    id: &str,
) -> Content {
    let api = &answer.status.api;
    let enabled = settings_cards::is_on(config, "enabled");
    let (api_tone, mut api_label) = if !api.configured {
        ("off", text("aegis_status_off"))
    } else if api.circuit == "open" {
        let now = chrono::Utc::now().timestamp_millis();
        let seconds = ((api.open_until.unwrap_or(now) - now) as f64 / 1000.0)
            .ceil()
            .max(1.0);
        (
            "open",
            text_with("aegis_status_open", &[("seconds", &seconds.to_string())]),
        )
    } else {
        ("ok", text("aegis_status_ok"))
    };
    if api_tone == "ok"
        && let Some(latency) = api.latency_p50_ms
    {
        api_label = format!(
            "{api_label} · {}",
            text_with(
                "aegis_status_latency",
                &[("ms", &latency.round().to_string())]
            )
        );
    }
    let queue = match (&answer.status.queue, enabled) {
        (Some(queue), true) => text_with(
            "aegis_queue",
            &[
                ("depth", &queue.depth.to_string()),
                ("concurrency", &queue.concurrency.to_string()),
            ],
        ),
        _ => String::new(),
    };
    let tab = |value: &str, label: &str, icon: &'static str, count: Option<String>| CountedTab {
        label: text(label),
        icon,
        href: format!("{}?sub={value}", link_to(id, PATH)),
        active: value == sub,
        count,
    };
    let pending = (answer.pending_count > 0).then(|| answer.pending_count.to_string());
    let (settings, review, modules) = match shown {
        Shown::Settings(settings) => (Some(*settings), None, Vec::new()),
        Shown::Review(review) => (None, Some(review), Vec::new()),
        Shown::Modules(modules) => (None, None, modules),
    };
    Content {
        enabled,
        may_edit: answer.can_edit,
        may_review: answer.can_review,
        configured: api.configured,
        asks_consent: config.get("trainingConsent").is_none_or(Value::is_null),
        consent: match config.get("trainingConsent").and_then(Value::as_bool) {
            Some(true) => "yes",
            Some(false) => "no",
            None => "",
        },
        api_tone,
        api_label,
        queue,
        tabs: vec![
            tab("settings", "aegis_sub_settings", "settings", None),
            tab("review", "aegis_sub_review", "inbox", pending),
            tab("modules", "aegis_sub_modules", "activity", None),
        ],
        sub,
        settings,
        review,
        modules,
        tested: None,
    }
}
