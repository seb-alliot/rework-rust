//! `/dashboard/{guild_id}/webhooks`: where the server's events are sent, and
//! what became of each delivery; `…/webhooks/{webhook_id}`: one of them. Htmx asks the
//! same addresses for a window: a form (`?new=1`, `?edit=1`) or a delivery
//! (`?delivery=`). A secret is only in the window its button asked for.
mod writes;

use chrono_tz::Tz;
use runique::prelude::serde_json::{self, Value};
use runique::{http::request::Request as Page, prelude::*};

use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        htmx_forms::is_from_htmx,
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, day_and_time, number, percent, text, text_with, texts},
    },
};
use crate::{
    common::response::Failure,
    guild::outgoing_webhooks::{self as hooks, LONGEST_NAME, log},
};
pub use writes::{create, remove, reveal, rotate, save, send_again, switch, test};

const TEMPLATE: &str = "pages/dashboard/integrations/outgoing_webhooks.html";
/// What the links and the forms change, for htmx.
const PART: &str = "pages/dashboard/integrations/_outgoing_webhooks_content.html";
/// More lines of the log, for htmx.
const MORE: &str = "pages/dashboard/integrations/_webhook_deliveries.html";
/// What opens over the page, for htmx.
const WINDOW: &str = "pages/dashboard/integrations/_webhook_window.html";
/// What they read the page under.
const NAME: &str = "webhooks";
/// What the windows read theirs under.
const WINDOW_NAME: &str = "window";
const PATH: &str = "/webhooks";
/// Listens to every event, those added later too.
const EVERY_EVENT: &str = "*";

const TEXTS: &[&str] = &[
    "common_delete",
    "common_reason_no_permission",
    "nav_outgoing_webhooks",
    "owh_add",
    "owh_back",
    "owh_copied",
    "owh_copy_snippet",
    "owh_cut_hint",
    "owh_cut_title",
    "owh_disabled",
    "owh_edit",
    "owh_empty_desc",
    "owh_empty_title",
    "owh_enabled",
    "owh_events_all_future",
    "owh_filter_label",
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
    "owh_log_empty",
    "owh_log_empty_desc",
    "owh_log_title",
    "owh_not_found",
    "owh_not_found_desc",
    "owh_page_desc",
    "owh_reactivate",
    "owh_reason_paused",
    "owh_refresh",
    "owh_retry_rule_2xx",
    "owh_retry_rule_cut",
    "owh_retry_rule_dedupe",
    "owh_retry_rule_privacy",
    "owh_retry_title",
    "owh_reveal",
    "owh_rotate",
    "owh_rotate_confirm",
    "owh_secret_desc",
    "owh_secret_title",
    "owh_subscribed_title",
    "owh_test",
    "owh_toggle_label",
];

/// Those of the windows.
const WINDOW_TEXTS: &[&str] = &[
    "common_cancel",
    "common_close",
    "owh_copied",
    "owh_copy",
    "owh_detail_attempts",
    "owh_detail_code",
    "owh_detail_duration",
    "owh_detail_id",
    "owh_detail_next",
    "owh_detail_no_body",
    "owh_detail_request",
    "owh_detail_response",
    "owh_detail_status",
    "owh_done",
    "owh_events_all",
    "owh_form_all_hint",
    "owh_form_all_in_group",
    "owh_form_events",
    "owh_form_name",
    "owh_form_name_hint",
    "owh_form_name_ph",
    "owh_form_none",
    "owh_form_url",
    "owh_form_url_hint",
    "owh_form_url_ph",
    "owh_reason_paused",
    "owh_redeliver",
    "owh_saved",
    "owh_secret_new_hint",
    "owh_secret_title",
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

/// What the address asks for.
#[derive(Default)]
struct Asked {
    id: Option<String>,
    new: bool,
    edit: bool,
    /// One of `OUTCOMES`.
    status: Option<String>,
    cursor: Option<String>,
    delivery: Option<String>,
}

impl Asked {
    fn by(request: &Page) -> Self {
        let named = |name: &str| request.get_query(name).map(str::to_string);
        let is_known = |status: &String| OUTCOMES.iter().any(|(name, ..)| name == status);
        Self {
            // The buttons of a webhook name it in their own address.
            id: request
                .get_path("webhook_id")
                .map(str::to_string)
                .or_else(|| named("id")),
            new: named("new").is_some(),
            edit: named("edit").is_some(),
            status: named("status").filter(is_known),
            cursor: named("cursor"),
            delivery: named("delivery"),
        }
    }

    /// The address of the webhook, its log filtered as it is.
    fn address(&self, page: &str) -> String {
        let Some(id) = &self.id else {
            return page.to_string();
        };
        let here = format!("{page}/{}", urlencoding::encode(id));
        filtered(&here, self.status.as_deref())
    }

    fn is_window(&self) -> bool {
        self.new || self.edit || self.delivery.is_some()
    }
}

/// The address of a webhook, its log showing the deliveries of `status`.
fn filtered(hook: &str, status: Option<&str>) -> String {
    match status {
        Some(status) => with(hook, "status", status),
        None => hook.to_string(),
    }
}

/// `address`, which also asks for `name`.
fn with(address: &str, name: &str, value: &str) -> String {
    let sign = if address.contains('?') { '&' } else { '?' };
    format!("{address}{sign}{name}={value}")
}

/// The secret of a webhook, for the one who asked to see it.
#[derive(Serialize)]
struct Shown {
    secret: String,
    is_new: bool,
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

/// What `pages/dashboard/integrations/_outgoing_webhooks_content.html` shows: a webhook
/// or the list.
#[derive(Serialize)]
struct WebhooksPage {
    may_manage: bool,
    address: String,
    is_missing: bool,
    /// Why no other can be added.
    full: Option<String>,
    /// What opens with it: the secret of a webhook just made.
    window: Option<Window>,
    /// The delivery that was open is sent again.
    closes_window: bool,
    open: Option<Open>,
    list: Vec<Row>,
    count: String,
    schedule: String,
    signature_check: &'static str,
    text: Texts,
}

/// What `pages/dashboard/integrations/_webhook_window.html` shows: one of the three.
#[derive(Serialize)]
struct Window {
    form: Option<Form>,
    secret: Option<Shown>,
    delivery: Option<Sent>,
    text: Texts,
}

/// A delivery, and what sends it again.
#[derive(Serialize)]
struct Sent {
    detail: Detail,
    again: String,
    /// Whether its webhook still sends.
    enabled: bool,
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
    /// Where its form is.
    edit: String,
    /// Where its buttons send.
    deeds: String,
    /// `?status=…`, kept by what they change.
    kept: String,
    row: Row,
    about: String,
    enabled: bool,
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
    events: Vec<String>,
    log_hint: String,
    filters: Vec<PageTab>,
    log: Log,
}

/// What `pages/dashboard/integrations/_webhook_deliveries.html` shows.
#[derive(Serialize)]
struct Log {
    lines: Vec<Line>,
    /// Where the next ones are.
    more: Option<String>,
    more_label: String,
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
    /// Where it is sent, the log staying filtered as it is.
    address: String,
    is_new: bool,
    title: String,
    save: String,
    name: String,
    url: String,
    hears_all: bool,
    longest_name: usize,
    groups: Vec<Group>,
}

#[derive(Serialize)]
struct Group {
    label: String,
    is_picked: bool,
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
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked::by(&request);
    // The others may not even read them.
    if is_from_htmx(&request.headers) && visit.member.access.can_manage_settings() {
        if asked.cursor.is_some() {
            return more_deliveries(&engine, &visit, request, &asked).await;
        }
        if asked.is_window() {
            return asked_window(&engine, &visit, request, &asked).await;
        }
    }
    show(&engine, &visit, request, &asked, None).await
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    shown: Option<Shown>,
) -> Result<Response, Failure> {
    let Some((shell, mut page)) = load(engine, visit, asked, shown).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_part = is_from_htmx(&request.headers);
    page.closes_window = is_part && asked.delivery.is_some();
    let (template, shell) = if is_part {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, NAME, &page))
}

/// The form or the delivery `asked` for, over the page.
async fn asked_window(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let answer: Answer = serde_json::from_value(hooks::all(&engine.db, visit.guild_id()).await?)?;
    let page = link_to(visit.guild_id(), PATH);
    let hook = answer
        .webhooks
        .iter()
        .find(|hook| Some(&hook.id) == asked.id.as_ref());
    let window = match (hook, asked.delivery.as_deref()) {
        (Some(hook), Some(delivery)) => {
            let missing = || {
                let why = text("owh_deliveries_error");
                Failure::refused(StatusCode::NOT_FOUND, &why)
            };
            let sent = hook.sent(engine, visit, asked, &page, delivery).await?;
            Window::of_delivery(sent.ok_or_else(missing)?)
        }
        (Some(hook), None) => {
            Window::of_form(Form::of(Some(hook), &answer.catalog, asked.address(&page)))
        }
        (None, _) if asked.id.is_some() => {
            let why = text("owh_not_found");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
        }
        (None, _) => match answer.full() {
            Some(why) => return Err(Failure::refused(StatusCode::BAD_REQUEST, &why)),
            None => Window::of_form(Form::of(None, &answer.catalog, page)),
        },
    };
    Ok(show_window(request, &window))
}

fn show_window(request: Page, window: &Window) -> Response {
    render_page(request, WINDOW, None, WINDOW_NAME, window)
}

/// The lines of the log after those shown.
async fn more_deliveries(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let answer: Answer = serde_json::from_value(hooks::all(&engine.db, visit.guild_id()).await?)?;
    let hook = answer
        .webhooks
        .iter()
        .find(|hook| Some(&hook.id) == asked.id.as_ref());
    let Some(hook) = hook else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = visit.timezone(engine).await?;
    let address = asked.address(&link_to(visit.guild_id(), PATH));
    let log = hook.log(engine, asked, &address, &zone).await?;
    Ok(render_page(request, MORE, None, "log", &log))
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
    shown: Option<Shown>,
) -> Result<Option<(Shell, WebhooksPage)>, Failure> {
    let id = visit.guild_id();
    let may_manage = visit.member.access.can_manage_settings();
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        async {
            // The others may not even read them.
            if !may_manage {
                return Ok(None);
            }
            let answer = hooks::all(&engine.db, id).await?;
            Ok::<_, Failure>(Some(serde_json::from_value::<Answer>(answer)?))
        },
        visit.timezone(engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(None);
    };
    let (answer, zone) = (answer?, zone?);
    let mut page = WebhooksPage {
        may_manage,
        is_missing: false,
        full: None,
        window: shown.map(Window::of_secret),
        closes_window: false,
        open: None,
        list: Vec::new(),
        count: String::new(),
        schedule: String::new(),
        signature_check: CHECK_OF_SIGNATURE,
        text: texts(TEXTS),
        address: link_to(id, PATH),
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
        page.full = answer.full();
        let open = asked
            .id
            .as_ref()
            .and_then(|asked| answer.webhooks.iter().find(|hook| hook.id == *asked));
        page.is_missing = asked.id.is_some() && open.is_none();
        match open {
            Some(hook) => {
                let opened = hook
                    .opened(engine, asked, &answer.limits, &page.address, &zone)
                    .await?;
                page.open = Some(opened);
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
    Ok(Some((shell, page)))
}

impl Answer {
    /// Why no other can be added.
    fn full(&self) -> Option<String> {
        let most = self.limits.max_webhooks;
        (self.webhooks.len() >= most)
            .then(|| text_with("owh_reason_limit", &[("max", &most.to_string())]))
    }
}

impl Window {
    fn empty() -> Self {
        Self {
            form: None,
            secret: None,
            delivery: None,
            text: texts(WINDOW_TEXTS),
        }
    }

    fn of_form(form: Form) -> Self {
        Self {
            form: Some(form),
            ..Self::empty()
        }
    }

    fn of_secret(secret: Shown) -> Self {
        Self {
            secret: Some(secret),
            ..Self::empty()
        }
    }

    fn of_delivery(delivery: Sent) -> Self {
        Self {
            delivery: Some(delivery),
            ..Self::empty()
        }
    }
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

    /// Its deliveries, those `asked` for, `address` being that of the page they are in.
    async fn log(
        &self,
        engine: &AEngine,
        asked: &Asked,
        address: &str,
        zone: &Tz,
    ) -> Result<Log, Failure> {
        let of_log = log::Asked {
            status: asked.status.clone().unwrap_or_default(),
            cursor: asked.cursor.clone().unwrap_or_default(),
            ..Default::default()
        };
        let deliveries = log::page(&engine.db, &self.id, &of_log).await?;
        let deliveries: Deliveries = serde_json::from_value(deliveries)?;
        Ok(Log {
            lines: deliveries
                .deliveries
                .iter()
                .map(|delivery| delivery.line(address, zone))
                .collect(),
            more: deliveries
                .next_cursor
                .map(|cursor| with(address, "cursor", &cursor)),
            more_label: text("owh_load_more"),
        })
    }

    /// The delivery `id`, `None` for one it hasn't. `page`: the address of the page.
    async fn sent(
        &self,
        engine: &AEngine,
        visit: &Visit,
        asked: &Asked,
        page: &str,
        id: &str,
    ) -> Result<Option<Sent>, Failure> {
        let Some(delivery) = log::find(&engine.db, &self.id, id).await? else {
            return Ok(None);
        };
        let delivery: Delivery = serde_json::from_value(log::shown(&delivery))?;
        let zone = visit.timezone(engine).await?;
        let again = format!("{page}/{}/deliveries/{}/redeliver", self.id, delivery.id);
        Ok(Some(Sent {
            detail: delivery.detail(&zone),
            again: filtered(&again, asked.status.as_deref()),
            enabled: self.enabled,
        }))
    }

    async fn opened(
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
                .map_or_else(|| text("owh_never"), |date| since(date, zone)),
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
            edit: with(&here, "edit", "1"),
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
            href: with(address, "delivery", &self.id),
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
    fn of(saved: Option<&Webhook>, catalog: &[Event], address: String) -> Self {
        let (title, save) = match saved {
            Some(_) => ("owh_form_edit_title", "common_save"),
            None => ("owh_form_create_title", "owh_form_create"),
        };
        Self {
            address,
            is_new: saved.is_none(),
            title: text(title),
            save: text(save),
            name: saved.map(|hook| hook.name.clone()).unwrap_or_default(),
            url: saved.map(|hook| hook.url.clone()).unwrap_or_default(),
            hears_all: saved.is_some_and(Webhook::hears_all),
            longest_name: LONGEST_NAME,
            groups: CATEGORIES
                .iter()
                .map(|(category, label)| {
                    let events: Vec<Choice> = catalog
                        .iter()
                        .filter(|event| event.category == *category)
                        .map(|event| Choice {
                            name: event.kind.clone(),
                            description: event.description.clone(),
                            is_picked: saved.is_some_and(|hook| hook.events.contains(&event.kind)),
                        })
                        .collect();
                    Group {
                        label: text(label),
                        is_picked: events.iter().all(|event| event.is_picked),
                        events,
                    }
                })
                .filter(|group: &Group| !group.events.is_empty())
                .collect(),
        }
    }
}

/// How long ago `date` was, the day after two of them.
fn since(date: &DateTime<Utc>, zone: &Tz) -> String {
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

fn indented(json: &Value) -> String {
    serde_json::to_string_pretty(json).unwrap_or_default()
}
