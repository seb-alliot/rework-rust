//! Each change of a member, a role, a channel or a message, with its state before
//! and after.
use chrono::{NaiveDate, NaiveTime, SecondsFormat};
use chrono_tz::Tz;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::{Tab, text_comparison::Comparison};
use crate::guild::discord_logs::structural_changes;
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, SelectOption, keeping},
    member_visit::Visit,
    page_links::link_to,
    route_answers::{query_in, read_answer},
    translated_texts::{day, number, text, text_with},
};

const BY_PAGE: i64 = 25;
/// The most days the bot keeps the changes (`auditDiffService.ts`).
const LONGEST_RETENTION: u32 = 3650;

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

#[derive(Deserialize)]
struct ConfigAnswer {
    config: Config,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    enabled: bool,
    retention_days: u32,
    capture_messages: bool,
    capture_members: bool,
    capture_roles: bool,
    capture_channels: bool,
    ignored_channel_ids: Vec<String>,
    ignored_user_ids: Vec<String>,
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
    is_on: bool,
    captures: Vec<Capture>,
    days: u32,
    most_days: u32,
    channels: Vec<Choice>,
    ignored_channels: Vec<String>,
    /// One by line.
    ignored_members: String,
}

#[derive(Serialize)]
struct Capture {
    name: &'static str,
    label: String,
    is_on: bool,
}

#[derive(Serialize)]
struct Filters {
    query: String,
    kinds: Vec<SelectOption>,
    executors: Vec<SelectOption>,
    from: String,
    to: String,
    /// The address without any filter, when there is one.
    reset: Option<String>,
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
    pub async fn ask(visit: &Visit, asked: Asked, zone: &Tz, may_manage: bool) -> Option<Self> {
        let page = asked.page.parse::<i64>().unwrap_or(1).max(1);
        let search = asked.search(page, zone);
        let (found, config, executors, channels) = tokio::join!(
            read_answer::<Found>(async {
                structural_changes::read(visit.engine(), visit.member.clone(), query_in(&search)?)
                    .await
            }),
            read_answer::<ConfigAnswer>(structural_changes::read_settings(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<Executors>(structural_changes::read_authors(
                visit.engine(),
                visit.member.clone()
            )),
            form_choices::writable_channels(visit),
        );
        let Found { events, total } = found?;
        let config = config.map(|answer| answer.config);
        let guild_id = visit.guild_id();
        let pages = (total + BY_PAGE - 1).div_euclid(BY_PAGE).max(1);
        let page_at = |page: i64| asked.address(guild_id, page);
        Some(Self {
            is_paused: config.as_ref().is_some_and(|config| !config.enabled),
            settings: config
                .filter(|_| may_manage)
                .map(|config| Settings::of(config, channels.unwrap_or_default())),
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
        })
    }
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
            reset: is_filtered.then(|| link_to(guild_id, Tab::Changes.path())),
            query: asked.q,
            from: asked.from,
            to: asked.to,
        }
    }
}

impl Settings {
    fn of(config: Config, channels: Vec<Choice>) -> Self {
        let capture = |name, label, is_on| Capture {
            name,
            label: text(label),
            is_on,
        };
        let saved: Vec<_> = config
            .ignored_channel_ids
            .iter()
            .cloned()
            .map(Some)
            .collect();
        Self {
            is_on: config.enabled,
            captures: vec![
                capture(
                    "captureMessages",
                    "audit_capture_messages",
                    config.capture_messages,
                ),
                capture(
                    "captureMembers",
                    "audit_capture_members",
                    config.capture_members,
                ),
                capture("captureRoles", "audit_capture_roles", config.capture_roles),
                capture(
                    "captureChannels",
                    "audit_capture_channels",
                    config.capture_channels,
                ),
            ],
            days: config.retention_days,
            most_days: LONGEST_RETENTION,
            channels: keeping(channels, &saved.iter().collect::<Vec<_>>(), "#"),
            ignored_channels: config.ignored_channel_ids,
            ignored_members: config.ignored_user_ids.join("\n"),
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
