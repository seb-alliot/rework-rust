//! Each change of a member, a role, a channel or a message, with its state before
//! and after.
use chrono::{NaiveDate, NaiveTime, SecondsFormat};
use chrono_tz::Tz;
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{Tab, text_comparison::Comparison};
use crate::pages::dashboard::shared::{
    form_choices::{self, SelectOption, keeping},
    member_visit::Visit,
    page_links::link_to,
    route_answers::{query_in, read_answer},
    translated_texts::{day, number, text, text_with},
};
use crate::{
    common::{db::now, response::Failure},
    entities::audit_logger_config,
    formulaires::discord_logs::ChangeRecording,
    guild::discord_logs::structural_changes,
};

const BY_PAGE: i64 = 25;

/// The kinds of changes: their label, their icon and their color.
const KINDS: [(&str, &str, &str, &str); 5] = [
    (
        "MESSAGE_UPDATE",
        "audit_type_message_update",
        "message-circle",
        "var(--series-7)",
    ),
    (
        "MEMBER_UPDATE",
        "audit_type_member_update",
        "users",
        "var(--series-3)",
    ),
    (
        "ROLE_UPDATE",
        "audit_type_role_update",
        "shield",
        "var(--series-2)",
    ),
    (
        "CHANNEL_UPDATE",
        "audit_type_channel_update",
        "hash",
        "var(--series-1)",
    ),
    (
        "CHANNEL_PERMISSIONS_UPDATE",
        "audit_type_channel_permissions_update",
        "lock",
        "var(--series-5)",
    ),
];

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    q: String,
    #[serde(rename = "type")]
    kind: String,
    executor: String,
    /// `2026-12-21`, as the next one.
    from: String,
    to: String,
    page: String,
}

/// `/audit-events`, as the bot answers it.
#[derive(Deserialize)]
struct Found {
    events: Vec<Event>,
    total: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    event_type: String,
    target_id: String,
    target_name: Option<String>,
    executor_name: Option<String>,
    channel_name: Option<String>,
    #[serde(default)]
    changes: Vec<Change>,
    reason: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Change {
    field: String,
    label: String,
    before: Value,
    after: Value,
    added: Vec<String>,
    removed: Vec<String>,
    reset: Vec<String>,
}

#[derive(Deserialize)]
struct Executors {
    executors: Vec<Executor>,
}

#[derive(Deserialize)]
struct Executor {
    id: String,
    name: String,
    count: i64,
}

#[derive(Serialize)]
pub struct StructuralChanges {
    is_paused: bool,
    /// For who may change them.
    settings: Option<Settings>,
    filters: Filters,
    total: String,
    events: Vec<EventRow>,
    pages: String,
    previous: Option<String>,
    next: Option<String>,
}

#[derive(Serialize)]
struct Settings {
    form: ChangeRecording,
    /// The page as it is filtered, which the answer shows again.
    action: String,
    /// Refused, it stays open.
    is_open: bool,
}

#[derive(Serialize)]
struct Filters {
    query: String,
    kinds: Vec<SelectOption>,
    executors: Vec<SelectOption>,
    from: String,
    to: String,
    /// The page without any filter.
    address: String,
    is_filtered: bool,
}

#[derive(Serialize)]
struct EventRow {
    label: String,
    icon: &'static str,
    color: &'static str,
    target: String,
    date: String,
    executor: String,
    channel: Option<String>,
    reason: Option<String>,
    changes: Vec<ChangeRow>,
}

/// One of the three: a text compared, what a list won and lost, or two values.
#[derive(Serialize)]
struct ChangeRow {
    label: String,
    comparison: Option<Comparison>,
    items: Vec<Item>,
    before: String,
    after: String,
}

#[derive(Serialize)]
struct Item {
    label: String,
    tone: &'static str,
}

impl StructuralChanges {
    /// `sent`: the settings, when they were refused.
    pub async fn ask(
        visit: &Visit,
        request: &Page,
        zone: &Tz,
        may_manage: bool,
        sent: Option<ChangeRecording>,
    ) -> Result<Option<Self>, Failure> {
        let asked: Asked = request.query().unwrap_or_default();
        let page = asked.page.parse::<i64>().unwrap_or(1).max(1);
        let search = asked.search(page, zone);
        let (found, saved, executors) = tokio::join!(
            read_answer::<Found>(async {
                structural_changes::read(visit.engine(), visit.member.clone(), query_in(&search)?)
                    .await
            }),
            saved_settings(request, visit.guild_id()),
            read_answer::<Executors>(structural_changes::read_authors(
                visit.engine(),
                visit.member.clone()
            )),
        );
        let saved = saved?;
        let Some(Found { events, total }) = found else {
            return Ok(None);
        };
        let guild_id = visit.guild_id();
        let pages = (total + BY_PAGE - 1).div_euclid(BY_PAGE).max(1);
        let page_at = |page: i64| asked.address(guild_id, page);
        let settings = if may_manage {
            Some(Settings {
                action: page_at(page),
                is_open: sent.is_some(),
                form: match sent {
                    Some(form) => form,
                    None => settings_form(request, visit, &saved).await,
                },
            })
        } else {
            None
        };
        Ok(Some(Self {
            is_paused: !saved.enabled,
            settings,
            total: text_with("audit_total_events", &[("n", &number(total))]),
            events: events
                .into_iter()
                .map(|event| EventRow::of(event, zone))
                .collect(),
            pages: text_with(
                "audit_page_of",
                &[("page", &number(page)), ("pages", &number(pages))],
            ),
            previous: (page > 1).then(|| page_at(page - 1)),
            next: (page < pages).then(|| page_at(page + 1)),
            filters: Filters::of(
                asked,
                executors.map_or_else(Vec::new, |answer| answer.executors),
                guild_id,
            ),
        }))
    }
}

/// The settings the member sent.
pub async fn sent_settings(request: &Page, visit: &Visit) -> Result<ChangeRecording, DbErr> {
    let saved = saved_settings(request, visit.guild_id()).await?;
    Ok(settings_form(request, visit, &saved).await)
}

/// What is kept; without a row, what the bot does then.
async fn saved_settings(
    request: &Page,
    guild_id: &str,
) -> Result<audit_logger_config::Model, DbErr> {
    let saved = audit_logger_config::Entity::find_by_id(guild_id)
        .one(request.db())
        .await?;
    Ok(saved.unwrap_or_else(|| audit_logger_config::Model {
        guild_id: guild_id.to_string(),
        enabled: false,
        retention_days: 90,
        capture_messages: true,
        capture_members: true,
        capture_roles: true,
        capture_channels: true,
        ignored_channel_ids: None,
        ignored_user_ids: None,
        created_at: now(),
        updated_at: now(),
    }))
}

/// The settings as they were sent, or else as they were last saved.
async fn settings_form(
    request: &Page,
    visit: &Visit,
    saved: &audit_logger_config::Model,
) -> ChangeRecording {
    let mut form = ChangeRecording::from_model(request, ChangeRecording::NAME, saved);
    let channels = saved.ignored_channel_ids.clone().unwrap_or_default();
    let kept: Vec<_> = channels.iter().cloned().map(Some).collect();
    let known = form_choices::writable_channels(visit).await;
    let known = keeping(
        known.unwrap_or_default(),
        &kept.iter().collect::<Vec<_>>(),
        "#",
    );
    form.offer(known.into_iter().map(|c| (c.id, c.name)).collect());
    if !form.is_submitted() {
        let members = saved.ignored_user_ids.clone().unwrap_or_default();
        form.add_value(ChangeRecording::IGNORED_CHANNELS, &channels.join(","));
        form.add_value(ChangeRecording::IGNORED_MEMBERS, &members.join("\n"));
    }
    form
}

impl Asked {
    /// Where the bot looks for them. The days are the server's, from their first
    /// instant to their last.
    fn search(&self, page: i64, zone: &Tz) -> String {
        let instant = |day: &str, time: Option<NaiveTime>| {
            let date: NaiveDate = day.parse().ok()?;
            let instant = date.and_time(time?).and_local_timezone(*zone).latest()?;
            let instant = instant.with_timezone(&Utc);
            Some(instant.to_rfc3339_opts(SecondsFormat::Millis, true))
        };
        let from = instant(&self.from, NaiveTime::from_hms_opt(0, 0, 0));
        let to = instant(&self.to, NaiveTime::from_hms_milli_opt(23, 59, 59, 999));
        with_values(
            format!("/audit-events?page={page}&pageSize={BY_PAGE}"),
            &[
                ("search", self.q.trim()),
                ("eventType", &self.kind),
                ("executorId", &self.executor),
                ("from", from.as_deref().unwrap_or_default()),
                ("to", to.as_deref().unwrap_or_default()),
            ],
        )
    }

    /// The same filters, at another page.
    fn address(&self, guild_id: &str, page: i64) -> String {
        with_values(
            format!("{}?page={page}", link_to(guild_id, Tab::Changes.path())),
            &self.filters(),
        )
    }

    fn filters(&self) -> [(&'static str, &str); 5] {
        [
            ("q", &self.q),
            ("type", &self.kind),
            ("executor", &self.executor),
            ("from", &self.from),
            ("to", &self.to),
        ]
    }
}

/// `address` with those of the `values` that aren't empty.
fn with_values(mut address: String, values: &[(&str, &str)]) -> String {
    for (key, value) in values.iter().filter(|(_, value)| !value.is_empty()) {
        address.push_str(&format!("&{key}={}", urlencoding::encode(value)));
    }
    address
}

impl Filters {
    fn of(asked: Asked, executors: Vec<Executor>, guild_id: &str) -> Self {
        let is_filtered = asked.filters().iter().any(|(_, value)| !value.is_empty());
        let kinds = KINDS
            .into_iter()
            .map(|(kind, label, ..)| SelectOption::of(kind, label, kind == asked.kind));
        let known = executors.into_iter().map(|executor| SelectOption {
            picked: executor.id == asked.executor,
            label: format!("{} ({})", executor.name, number(executor.count)),
            value: executor.id,
        });
        Self {
            kinds: std::iter::once(SelectOption::of(
                "",
                "audit_filter_all_types",
                asked.kind.is_empty(),
            ))
            .chain(kinds)
            .collect(),
            executors: std::iter::once(SelectOption::of(
                "",
                "audit_filter_all_executors",
                asked.executor.is_empty(),
            ))
            .chain(known)
            .collect(),
            address: link_to(guild_id, Tab::Changes.path()),
            is_filtered,
            query: asked.q,
            from: asked.from,
            to: asked.to,
        }
    }
}

impl EventRow {
    fn of(event: Event, zone: &Tz) -> Self {
        let kind = KINDS.iter().find(|(kind, ..)| *kind == event.event_type);
        let (label, icon, color) = kind.map_or(
            (event.event_type, "git-compare", "var(--on-surface-variant)"),
            |(_, label, icon, color)| (text(label), *icon, *color),
        );
        let at = event.created_at;
        Self {
            label,
            icon,
            color,
            target: event.target_name.unwrap_or(event.target_id),
            date: format!(
                "{} {}",
                day(&at, zone),
                at.with_timezone(zone).format("%H:%M")
            ),
            executor: event
                .executor_name
                .unwrap_or_else(|| text("audit_unknown_executor")),
            channel: event.channel_name,
            reason: event.reason,
            changes: event.changes.into_iter().map(ChangeRow::of).collect(),
        }
    }
}

impl ChangeRow {
    fn of(change: Change) -> Self {
        let mut items = Vec::new();
        for (sign, tone, list) in [
            ('+', "success", change.added),
            ('−', "danger", change.removed),
            ('±', "neutral", change.reset),
        ] {
            items.extend(list.into_iter().map(|item| Item {
                label: format!("{sign} {item}"),
                tone,
            }));
        }
        Self {
            // A message is compared; the other fields are a word or two.
            comparison: (change.field == "content").then(|| {
                Comparison::of(
                    change.before.as_str().unwrap_or_default(),
                    change.after.as_str().unwrap_or_default(),
                )
            }),
            before: value_name(&change.before),
            after: value_name(&change.after),
            label: change.label,
            items,
        }
    }
}

fn value_name(value: &Value) -> String {
    match value {
        Value::Bool(true) => text("common_yes"),
        Value::Bool(false) => text("common_no"),
        Value::String(value) if !value.is_empty() => value.clone(),
        Value::Null | Value::String(_) => text("audit_empty_value"),
        value => value.to_string(),
    }
}
