//! What the address asks for, and the filters of the page.
use chrono::{NaiveDate, NaiveTime, SecondsFormat};
use chrono_tz::Tz;
use runique::prelude::*;

use super::{BY_PAGE, events::Executor};
use crate::Tab;
use pages_core::dashboard::shared::{
    forms::form_choices::SelectOption, page::page_links::link_to, writing::translated_texts::number,
};

/// The kinds of changes: their label, their icon and their color.
pub(super) const KINDS: [(&str, &str, &str, &str); 5] = [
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
    pub(super) page: String,
}

#[derive(Serialize)]
pub(super) struct Filters {
    query: String,
    kinds: Vec<SelectOption>,
    pub(super) executors: Vec<SelectOption>,
    from: String,
    to: String,
    /// The page without any filter.
    address: String,
    is_filtered: bool,
}

impl Asked {
    /// Where the bot looks for them. The days are the server's, from their first
    /// instant to their last.
    pub(super) fn search(&self, page: i64, zone: &Tz) -> String {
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
    pub(super) fn address(&self, guild_id: &str, page: i64) -> String {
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
    pub(super) fn of(asked: Asked, executors: Vec<Executor>, guild_id: &str) -> Self {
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
