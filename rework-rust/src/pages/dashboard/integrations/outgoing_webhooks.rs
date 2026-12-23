//! `/dashboard/{guild_id}/webhooks`: where the server's events are sent, and
//! what became of each delivery. What is open is in the address: `?id=`, its
//! `?delivery=` and `?secret=1`, or a form (`?new=1`, `?edit=1`).
use chrono_tz::Tz;
use runique::prelude::serde_json::{self, Value};
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, ago, day_and_time, number, percent, text, text_with, texts},
    },
};
use crate::{
    common::response::Failure,
    guild::outgoing_webhooks::{self as hooks, LONGEST_NAME, log},
};

const TEMPLATE: &str = "pages/dashboard/integrations/outgoing_webhooks.html";
const PATH: &str = "/webhooks";
const API: &str = "/outgoing-webhooks";
/// Listens to every event, those added later too.
const EVERY_EVENT: &str = "*";

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_close",
    "common_delete",
    "common_reason_no_permission",
    "common_save",
    "nav_outgoing_webhooks",
    "owh_add",
    "owh_back",
    "owh_copied",
    "owh_copy",
    "owh_copy_snippet",
    "owh_cut_hint",
    "owh_cut_title",
    "owh_delete_desc",
    "owh_detail_attempts",
    "owh_detail_code",
    "owh_detail_duration",
    "owh_detail_id",
    "owh_detail_next",
    "owh_detail_no_body",
    "owh_detail_request",
    "owh_detail_response",
    "owh_detail_status",
    "owh_disabled",
    "owh_edit",
    "owh_empty_desc",
    "owh_empty_title",
    "owh_enabled",
    "owh_events_all",
    "owh_events_all_future",
    "owh_filter_label",
    "owh_form_all_hint",
    "owh_form_all_in_group",
    "owh_form_create",
    "owh_form_create_title",
    "owh_form_edit_title",
    "owh_form_events",
    "owh_form_events_required",
    "owh_form_https_required",
    "owh_form_name",
    "owh_form_name_hint",
    "owh_form_name_ph",
    "owh_form_url",
    "owh_form_url_hint",
    "owh_form_url_ph",
    "owh_header_delivery",
    "owh_header_event",
    "owh_header_event_id",
    "owh_header_signature",
    "owh_howto_desc",
    "owh_howto_title",
    "owh_kpi_last_delivery",
    "owh_kpi_pending",
    "owh_kpi_success_rate",
    "owh_list_title",
    "owh_load_more",
    "owh_log_empty",
    "owh_log_empty_desc",
    "owh_log_title",
    "owh_not_found",
    "owh_not_found_desc",
    "owh_page_desc",
    "owh_reactivate",
    "owh_reason_paused",
    "owh_redeliver",
    "owh_retry_rule_2xx",
    "owh_retry_rule_cut",
    "owh_retry_rule_dedupe",
    "owh_retry_rule_privacy",
    "owh_retry_title",
    "owh_reveal",
    "owh_rotate",
    "owh_rotate_confirm",
    "owh_secret_desc",
    "owh_secret_new_hint",
    "owh_secret_title",
    "owh_subscribed_title",
    "owh_test",
    "owh_test_error",
    "owh_toggle_label",
];

/// The groups of the catalog.
const CATEGORIES: [(&str, &str); 5] = [
    ("members", "owh_cat_members"),
    ("moderation", "owh_cat_moderation"),
    ("tickets", "owh_cat_tickets"),
    ("community", "owh_cat_community"),
    ("server", "owh_cat_server"),
];

/// How a delivery ended: the word in the database, its text, its tone.
const OUTCOMES: [(&str, &str, &str); 3] = [
    ("SUCCESS", "owh_delivery_success", "success"),
    ("FAILED", "owh_delivery_failed", "danger"),
    ("PENDING", "owh_delivery_pending", "warning"),
];

const CHECK_OF_SIGNATURE: &str = r#"import crypto from 'node:crypto';

// rawBody: the exact body received, before any JSON.parse.
export function verifyKotbo(rawBody, header, secret, toleranceSec = 300) {
  const parts = Object.fromEntries(header.split(',').map((p) => p.split('=')));
  const t = Number(parts.t);
  if (!t || Math.abs(Date.now() / 1000 - t) > toleranceSec) return false;
  const expected = crypto.createHmac('sha256', secret).update(`${t}.${rawBody}`).digest();
  const received = Buffer.from(parts.v1 ?? '', 'hex');
  return received.length === expected.length && crypto.timingSafeEqual(received, expected);
}"#;

#[derive(Default, Deserialize)]
pub struct Asked {
    id: Option<String>,
    new: Option<String>,
    edit: Option<String>,
    /// `new` for one that was just made.
    secret: Option<String>,
    status: Option<String>,
    cursor: Option<String>,
    delivery: Option<String>,
}

/// What `hooks::all` gives.
#[derive(Deserialize)]
struct Answer {
    webhooks: Vec<Webhook>,
    catalog: Vec<Event>,
    limits: Limits,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limits {
    max_webhooks: usize,
    max_attempts: i64,
    retention_days: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Webhook {
    id: String,
    name: String,
    url: String,
    events: Vec<String>,
    enabled: bool,
    disabled_reason: Option<String>,
    consecutive_failures: i64,
    last_delivery_at: Option<DateTime<Utc>>,
    last_status_code: Option<i64>,
    created_at: DateTime<Utc>,
    last24h: LastDay,
}

#[derive(Deserialize)]
struct LastDay {
    success: i64,
    failed: i64,
    pending: i64,
}

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    category: String,
    description: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Deliveries {
    deliveries: Vec<Delivery>,
    next_cursor: Option<String>,
}

/// Its request and its answer are only read for the open one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Delivery {
    id: String,
    event: String,
    status: String,
    attempts: i64,
    response_status: Option<i64>,
    duration_ms: Option<i64>,
    next_attempt_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    payload: Option<Value>,
    response_body: Option<String>,
}

/// What `pages/dashboard/integrations/outgoing_webhooks.html` shows: a form, a webhook or the list.
#[derive(Serialize)]
struct WebhooksPage {
    may_manage: bool,
    address: String,
    api: String,
    is_missing: bool,
    /// Why no other can be added.
    full: Option<String>,
    form: Option<Form>,
    open: Option<Open>,
    list: Vec<Row>,
    count: String,
    schedule: String,
    signature_check: &'static str,
    text: Texts,
}

#[derive(Serialize)]
struct Row {
    href: String,
    name: String,
    host: String,
    path: String,
    events: String,
    success: String,
    state: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Open {
    address: String,
    api: String,
    row: Row,
    about: String,
    enabled: bool,
    /// Why it was turned off by itself.
    cut: Option<String>,
    failing: Option<Failing>,
    delete_question: String,
    rotate_question: String,
    tested: String,
    last_day: String,
    last_delivery: String,
    last_answer: String,
    pending: String,
    pending_hint: String,
    /// `None` until it is asked for: showing it is logged.
    secret: Option<String>,
    /// Why it can't be shown.
    secret_refusal: Option<String>,
    is_new_secret: bool,
    hears_all: bool,
    events: Vec<String>,
    log_hint: String,
    filters: Vec<PageTab>,
    log: Vec<Line>,
    more: Option<String>,
    delivery: Option<Detail>,
}

#[derive(Serialize)]
struct Failing {
    title: String,
    hint: String,
}

#[derive(Serialize)]
struct Line {
    href: String,
    event: String,
    result: String,
    tone: &'static str,
    facts: Vec<String>,
}

#[derive(Serialize)]
struct Detail {
    id: String,
    event: String,
    date: String,
    status: String,
    tone: &'static str,
    code: Option<i64>,
    attempts: i64,
    duration: Option<String>,
    next: Option<String>,
    request: String,
    response: Option<String>,
}

#[derive(Serialize)]
struct Form {
    /// The method and the address, for `data-writes`.
    writes: String,
    /// Where to go once it is saved.
    then: String,
    cancel: String,
    is_new: bool,
    name: String,
    url: String,
    hears_all: bool,
    longest_name: usize,
    groups: Vec<Group>,
}

#[derive(Serialize)]
struct Group {
    label: String,
    events: Vec<Choice>,
}

#[derive(Serialize)]
struct Choice {
    name: String,
    description: String,
    is_picked: bool,
}

pub async fn webhooks(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let id = visit.guild_id();
    let api = format!("/api/dashboard/guilds/{id}{API}");
    let may_manage = visit.member.access.can_manage_settings();
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        async {
            // The others may not even read them.
            if !may_manage {
                return Ok(None);
            }
            let answer = hooks::all(&engine.db, id).await?;
            Ok::<_, Failure>(Some(serde_json::from_value::<Answer>(answer)?))
        },
        visit.timezone(&engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (answer, zone) = (answer?, zone?);
    let address = link_to(id, PATH);
    let mut page = WebhooksPage {
        may_manage,
        api: api.clone(),
        is_missing: false,
        full: None,
        form: None,
        open: None,
        list: Vec::new(),
        count: String::new(),
        schedule: String::new(),
        signature_check: CHECK_OF_SIGNATURE,
        text: texts(TEXTS),
        address,
    };
    if let Some(answer) = answer {
        page.count = text_with(
            "owh_list_desc",
            &[
                ("count", &answer.webhooks.len().to_string()),
                ("max", &answer.limits.max_webhooks.to_string()),
            ],
        );
        page.schedule = text_with(
            "owh_retry_rule_schedule",
            &[("attempts", &answer.limits.max_attempts.to_string())],
        );
        page.full = (answer.webhooks.len() >= answer.limits.max_webhooks).then(|| {
            text_with(
                "owh_reason_limit",
                &[("max", &answer.limits.max_webhooks.to_string())],
            )
        });
        let open = asked
            .id
            .as_ref()
            .and_then(|asked| answer.webhooks.iter().find(|hook| hook.id == *asked));
        page.is_missing = asked.id.is_some() && open.is_none();
        match open {
            Some(hook) if asked.edit.is_some() => {
                page.form = Some(Form::of(Some(hook), &answer.catalog, &page.address, &api));
            }
            Some(hook) => {
                page.open = Some(
                    hook.opened(
                        &engine,
                        &visit,
                        &asked,
                        &answer.limits,
                        &page.address,
                        &zone,
                    )
                    .await?,
                );
            }
            None if asked.new.is_some() && page.full.is_none() => {
                page.form = Some(Form::of(None, &answer.catalog, &page.address, &api));
            }
            None => {
                page.list = answer
                    .webhooks
                    .iter()
                    .map(|hook| hook.row(&page.address))
                    .collect();
            }
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "webhooks", &page).await)
}

impl Webhook {
    fn hears_all(&self) -> bool {
        self.events.iter().any(|event| event == EVERY_EVENT)
    }

    fn row(&self, address: &str) -> Row {
        let done = self.last24h.success + self.last24h.failed;
        let (host, path) = split_url(&self.url);
        let (state, tone) = match (self.enabled, &self.disabled_reason) {
            (false, Some(_)) => ("owh_state_cut", "danger"),
            (false, None) => ("owh_state_paused", "neutral"),
            _ if self.consecutive_failures > 0 => ("owh_state_failing", "warning"),
            _ => ("owh_state_active", "success"),
        };
        Row {
            href: format!("{address}?id={}", self.id),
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

    async fn opened(
        &self,
        engine: &AEngine,
        visit: &Visit,
        asked: &Asked,
        limits: &Limits,
        address: &str,
        zone: &Tz,
    ) -> Result<Open, Failure> {
        let status = asked
            .status
            .as_deref()
            .filter(|status| OUTCOMES.iter().any(|(name, ..)| name == status));
        let of_log = log::Asked {
            status: status.unwrap_or_default().to_string(),
            cursor: asked.cursor.clone().unwrap_or_default(),
            ..Default::default()
        };
        let (deliveries, delivery, secret) = tokio::join!(
            log::page(&engine.db, &self.id, &of_log),
            async {
                match asked.delivery.as_deref() {
                    Some(id) => log::find(&engine.db, &self.id, id).await,
                    None => Ok(None),
                }
            },
            async {
                match asked.secret {
                    Some(_) => hooks::reveal(&engine.db, &visit.member, &self.id)
                        .await
                        .map(Some),
                    None => Ok(None),
                }
            },
        );
        let deliveries: Deliveries = serde_json::from_value(deliveries?)?;
        let delivery: Option<Delivery> = delivery?
            .map(|delivery| serde_json::from_value(log::shown(&delivery)))
            .transpose()?;
        let (secret, secret_refusal) = match secret {
            Ok(secret) => (secret, None),
            Err(Failure::Refused(_, why)) => (None, why["error"].as_str().map(str::to_string)),
            Err(failure) => return Err(failure),
        };
        let row = self.row(address);
        let here = row.href.clone();
        let filtered = |status: Option<&str>| match status {
            Some(status) => format!("{here}&status={status}"),
            None => here.clone(),
        };
        let count = |value: i64| value.to_string();
        Ok(Open {
            api: format!(
                "/api/dashboard/guilds/{}{API}/{}",
                visit.guild_id(),
                self.id
            ),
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
            tested: text_with(
                "owh_attempt_ok",
                &[
                    ("status", "{result.responseStatus}"),
                    ("ms", "{result.durationMs}"),
                ],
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
                .map_or_else(|| text("owh_never"), ago),
            last_answer: self.last_status_code.map_or_else(
                || text("owh_kpi_no_code"),
                |code| text_with("owh_kpi_last_code", &[("code", &count(code))]),
            ),
            pending: number(self.last24h.pending),
            pending_hint: text_with(
                "owh_kpi_pending_hint",
                &[("attempts", &count(limits.max_attempts))],
            ),
            secret,
            secret_refusal,
            is_new_secret: asked.secret.as_deref() == Some("new"),
            hears_all: self.hears_all(),
            events: self.events.clone(),
            log_hint: text_with("owh_log_desc", &[("days", &count(limits.retention_days))]),
            filters: std::iter::once((None, "owh_filter_all"))
                .chain(OUTCOMES.map(|(name, label, _)| (Some(name), label)))
                .map(|(name, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: filtered(name),
                    active: name == status,
                })
                .collect(),
            more: deliveries
                .next_cursor
                .map(|cursor| format!("{}&cursor={cursor}", filtered(status))),
            log: deliveries
                .deliveries
                .iter()
                .map(|delivery| delivery.line(&filtered(status), zone))
                .collect(),
            delivery: delivery.map(|delivery| delivery.detail(zone)),
            address: here,
            row,
        })
    }
}

impl Delivery {
    fn outcome(&self) -> (String, &'static str) {
        OUTCOMES
            .into_iter()
            .find(|(name, ..)| *name == self.status)
            .map_or_else(
                || (self.status.clone(), "neutral"),
                |(_, label, tone)| (text(label), tone),
            )
    }

    fn duration(&self) -> Option<String> {
        self.duration_ms.map(|time| format!("{} ms", number(time)))
    }

    /// When it is tried again.
    fn next(&self, zone: &Tz) -> Option<String> {
        self.next_attempt_at
            .as_ref()
            .filter(|_| self.status == "PENDING")
            .map(|date| day_and_time(date, zone))
    }

    fn line(&self, address: &str, zone: &Tz) -> Line {
        let (status, tone) = self.outcome();
        Line {
            href: format!("{address}&delivery={}#delivery", self.id),
            event: self.event.clone(),
            result: self.response_status.map_or(status, |code| code.to_string()),
            tone,
            facts: [
                self.next(zone)
                    .map(|date| text_with("owh_retry_at", &[("date", &date)])),
                (self.attempts > 1)
                    .then(|| text_with("owh_attempts", &[("count", &self.attempts.to_string())])),
                self.duration(),
                Some(day_and_time(&self.created_at, zone)),
            ]
            .into_iter()
            .flatten()
            .collect(),
        }
    }

    fn detail(self, zone: &Tz) -> Detail {
        let (status, tone) = self.outcome();
        Detail {
            date: day_and_time(&self.created_at, zone),
            duration: self.duration(),
            next: self.next(zone),
            request: self.payload.as_ref().map(indented).unwrap_or_default(),
            response: self
                .response_body
                .filter(|body| !body.is_empty())
                .map(|body| serde_json::from_str(&body).map_or(body, |json| indented(&json))),
            id: self.id,
            event: self.event,
            status,
            tone,
            code: self.response_status,
            attempts: self.attempts,
        }
    }
}

impl Form {
    fn of(saved: Option<&Webhook>, catalog: &[Event], address: &str, api: &str) -> Self {
        let here = saved.map(|hook| format!("{address}?id={}", hook.id));
        Self {
            writes: saved.map_or_else(
                || format!("POST {api}"),
                |hook| format!("PATCH {api}/{}", hook.id),
            ),
            then: here
                .clone()
                .unwrap_or_else(|| format!("{address}?id={{webhook.id}}&secret=new")),
            cancel: here.unwrap_or_else(|| address.to_string()),
            is_new: saved.is_none(),
            name: saved.map(|hook| hook.name.clone()).unwrap_or_default(),
            url: saved.map(|hook| hook.url.clone()).unwrap_or_default(),
            hears_all: saved.is_some_and(Webhook::hears_all),
            longest_name: LONGEST_NAME,
            groups: CATEGORIES
                .iter()
                .map(|(category, label)| Group {
                    label: text(label),
                    events: catalog
                        .iter()
                        .filter(|event| event.category == *category)
                        .map(|event| Choice {
                            name: event.kind.clone(),
                            description: event.description.clone(),
                            is_picked: saved.is_some_and(|hook| hook.events.contains(&event.kind)),
                        })
                        .collect(),
                })
                .filter(|group: &Group| !group.events.is_empty())
                .collect(),
        }
    }
}

/// `example.com` and `/hook?key=1` of `https://example.com/hook?key=1`.
fn split_url(url: &str) -> (&str, &str) {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()))
}

fn indented(json: &Value) -> String {
    serde_json::to_string_pretty(json).unwrap_or_default()
}
