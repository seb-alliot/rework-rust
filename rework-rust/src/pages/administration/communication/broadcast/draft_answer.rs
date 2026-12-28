//! What the bot answers to a draft, sent or only tried: what is said of it, and the
//! servers it didn't reach. The history is read again by the page.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
};

use tools::{
    forms::htmx_forms::telling_script,
    writing::translated_texts::{number, text, text_with},
};

const TEMPLATE: &str = "pages/administration/_broadcast_answer.html";

/// The event `compose.js` waits for.
const EVENT: &str = "kotbo:broadcast";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DraftAnswer {
    dry_run: bool,
    scheduled_at: Option<String>,
    success_count: i64,
    fail_count: i64,
    total_targeted: i64,
    warnings: Vec<String>,
    failures: Vec<NotReached>,
}

/// A server the announcement didn't reach.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotReached {
    status: String,
    guild_name: String,
    reason: Option<String>,
}

/// What the template shows.
#[derive(Serialize)]
struct Shown<'a> {
    warnings: &'a [String],
    failures: Vec<Failure<'a>>,
}

#[derive(Serialize)]
struct Failure<'a> {
    label: String,
    tone: &'static str,
    server: &'a str,
    reason: &'a str,
}

impl NotReached {
    fn shown(&self) -> Failure<'_> {
        let (label, tone) = if self.status == "SKIPPED" {
            ("cns_bc_rep_skipped", "warning")
        } else {
            ("adm_announce_failed", "danger")
        };
        Failure {
            label: text(label),
            tone,
            server: &self.guild_name,
            reason: self.reason.as_deref().unwrap_or_default(),
        }
    }
}

impl DraftAnswer {
    pub fn read(answer: Value) -> Self {
        serde_json::from_value(answer).unwrap_or_default()
    }

    /// `None` for one that is planned: the browser knows its time zone.
    fn said(&self) -> Option<String> {
        if self.dry_run {
            let count = number(self.total_targeted);
            Some(text_with("cns_bc_dry_run_result", &[("count", &count)]))
        } else if self.scheduled_at.is_some() {
            None
        } else {
            let [success, failed, total] =
                [self.success_count, self.fail_count, self.total_targeted]
                    .map(|count| count.to_string());
            let counts = [
                ("success", success.as_str()),
                ("failed", failed.as_str()),
                ("total", total.as_str()),
            ];
            Some(text_with("cns_bc_sent", &counts))
        }
    }

    pub fn shown(&self, mut request: Page) -> Response {
        let shown = Shown {
            warnings: &self.warnings,
            failures: self.failures.iter().map(NotReached::shown).collect(),
        };
        request.context.insert("answer", &shown);
        let part = match request.render(TEMPLATE) {
            Ok(part) => part,
            Err(failure) => return failure.into_response(),
        };
        let about = json!({
            "isDry": self.dry_run,
            "scheduledAt": self.scheduled_at,
            "warnings": self.warnings,
            "hasFailures": !self.failures.is_empty(),
        });
        telling_script(part, self.said().as_deref(), EVENT, &about)
    }
}
