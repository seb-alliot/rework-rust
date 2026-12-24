//! A webhook in the list, and the one opened.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked, EVERY_EVENT, address_with,
    bot_answers::{Limits, Webhook},
    deliveries::{Failing, Log, OUTCOMES},
    filtered,
};
use base::common::web::response::Failure;
use guild_outgoing_webhooks as hooks;
use pages_core::dashboard::shared::{
    figures::measures::PageTab,
    writing::translated_texts::{day_and_time, number, percent, text, text_with},
};

pub(super) const CHECK_OF_SIGNATURE: &str = r#"import crypto from 'node:crypto';

// rawBody: the exact body received, before any JSON.parse.
export function verifyKotbo(rawBody, header, secret, toleranceSec = 300) {
  const parts = Object.fromEntries(header.split(',').map((p) => p.split('=')));
  const t = Number(parts.t);
  if (!t || Math.abs(Date.now() / 1000 - t) > toleranceSec) return false;
  const expected = crypto.createHmac('sha256', secret).update(`${t}.${rawBody}`).digest();
  const received = Buffer.from(parts.v1 ?? '', 'hex');
  return received.length === expected.length && crypto.timingSafeEqual(received, expected);
}"#;

#[derive(Serialize)]
pub(super) struct Row {
    href: String,
    pub(super) name: String,
    host: String,
    path: String,
    pub(super) events: String,
    success: String,
    state: String,
    tone: &'static str,
}

#[derive(Serialize)]
pub(super) struct Open {
    pub(super) address: String,
    /// Where its form is.
    pub(super) edit: String,
    /// Where its buttons send.
    deeds: String,
    /// `?status=…`, kept by what they change.
    kept: String,
    row: Row,
    about: String,
    pub(super) enabled: bool,
    /// Why it was turned off by itself.
    cut: Option<String>,
    failing: Option<Failing>,
    delete_question: String,
    rotate_question: String,
    last_day: String,
    last_delivery: String,
    last_answer: String,
    pending: String,
    pending_hint: String,
    hears_all: bool,
    pub(super) events: Vec<String>,
    log_hint: String,
    filters: Vec<PageTab>,
    log: Log,
}

impl Webhook {
    pub(super) fn hears_all(&self) -> bool {
        self.events.iter().any(|event| event == EVERY_EVENT)
    }

    pub(super) fn row(&self, address: &str) -> Row {
        let done = self.last24h.success + self.last24h.failed;
        let (host, path) = split_url(&self.url);
        let (state, tone) = match (self.enabled, &self.disabled_reason) {
            (false, Some(_)) => ("owh_state_cut", "danger"),
            (false, None) => ("owh_state_paused", "neutral"),
            _ if self.consecutive_failures > 0 => ("owh_state_failing", "warning"),
            _ => ("owh_state_active", "success"),
        };
        Row {
            href: format!("{address}/{}", self.id),
            name: self.name.clone(),
            host: host.to_string(),
            path: path.to_string(),
            events: match self.events.as_slice() {
                _ if self.hears_all() => text("owh_events_all"),
                [event] => event.clone(),
                events => text_with("owh_events_count", &[("count", &events.len().to_string())]),
            },
            success: if done == 0 {
                "—".to_string()
            } else {
                percent(self.last24h.success as f64 * 100.0 / done as f64, 0)
            },
            state: text(state),
            tone,
        }
    }

    pub(super) async fn opened(
        &self,
        engine: &AEngine,
        asked: &Asked,
        limits: &Limits,
        page: &str,
        zone: &Tz,
    ) -> Result<Open, Failure> {
        let here = asked.address(page);
        let log = self.log(engine, asked, &here, zone).await?;
        let row = self.row(page);
        let status = asked.status.as_deref();
        let count = |value: i64| value.to_string();
        Ok(Open {
            deeds: format!("{page}/{}", self.id),
            kept: status
                .map(|status| format!("?status={status}"))
                .unwrap_or_default(),
            about: text_with(
                "owh_meta_line",
                &[
                    ("events", &row.events),
                    ("date", &day_and_time(&self.created_at, zone)),
                ],
            ),
            enabled: self.enabled,
            cut: self.disabled_reason.clone().filter(|_| !self.enabled),
            failing: (self.enabled && self.consecutive_failures > 0).then(|| Failing {
                title: text_with(
                    "owh_failing_title",
                    &[("count", &count(self.consecutive_failures))],
                ),
                hint: text_with(
                    "owh_failing_hint",
                    &[("limit", &hooks::MOST_FAILURES.to_string())],
                ),
            }),
            delete_question: format!(
                "{}\n\n{}",
                text_with("owh_delete_title", &[("name", &self.name)]),
                text("owh_delete_desc")
            ),
            rotate_question: format!(
                "{}\n\n{}",
                text("owh_rotate_title"),
                text("owh_rotate_desc")
            ),
            last_day: text_with(
                "owh_kpi_last24h",
                &[
                    ("success", &number(self.last24h.success)),
                    ("failed", &number(self.last24h.failed)),
                ],
            ),
            last_delivery: self
                .last_delivery_at
                .as_ref()
                .map_or_else(|| text("owh_never"), |date| time_since(date, zone)),
            last_answer: self.last_status_code.map_or_else(
                || text("owh_kpi_no_code"),
                |code| text_with("owh_kpi_last_code", &[("code", &count(code))]),
            ),
            pending: number(self.last24h.pending),
            pending_hint: text_with(
                "owh_kpi_pending_hint",
                &[("attempts", &count(limits.max_attempts))],
            ),
            hears_all: self.hears_all(),
            events: self.events.clone(),
            log_hint: text_with("owh_log_desc", &[("days", &count(limits.retention_days))]),
            filters: std::iter::once((None, "owh_filter_all"))
                .chain(OUTCOMES.map(|(name, label, _)| (Some(name), label)))
                .map(|(name, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: filtered(&row.href, name),
                    active: name == status,
                })
                .collect(),
            log,
            edit: address_with(&here, "edit", "1"),
            address: here,
            row,
        })
    }
}

/// How long ago `date` was, the day after two of them.
fn time_since(date: &DateTime<Utc>, zone: &Tz) -> String {
    let minutes = ((Utc::now() - date).num_seconds() as f64 / 60.0).round() as i64;
    let hours = (minutes as f64 / 60.0).round() as i64;
    match minutes {
        ..1 => text("owh_just_now"),
        1..60 => text_with("owh_minutes_ago", &[("count", &minutes.to_string())]),
        _ if hours < 48 => text_with("owh_hours_ago", &[("count", &hours.to_string())]),
        _ => day_and_time(date, zone),
    }
}

/// `example.com` and `/hook?key=1` of `https://example.com/hook?key=1`.
fn split_url(url: &str) -> (&str, &str) {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()))
}
