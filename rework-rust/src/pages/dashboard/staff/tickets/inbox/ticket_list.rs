//! The views of the inbox and the tickets they list.
use runique::{chrono_tz::Tz, prelude::*};

use super::{
    DISCORD_IMAGES,
    bot_answers::Row,
    wording::{age, status_label, tone_of},
};
use base_writing::format::initial;
use dashboard_frame::visit::network_origins::NetworkOrigins;
use tools::writing::translated_texts::{date_and_time, text};

pub(super) const VIEWS: [&str; 8] = [
    "open",
    "unassigned",
    "mine",
    "waiting_staff",
    "breached",
    "pending",
    "closed",
    "all",
];

/// The views of work to do: empty, they are done.
pub(super) const WORK_VIEWS: [&str; 5] =
    ["open", "mine", "unassigned", "waiting_staff", "breached"];

#[derive(Serialize)]
pub(super) struct ViewGroup {
    pub(super) title: String,
    pub(super) entries: Vec<ViewEntry>,
}

#[derive(Serialize, Clone)]
pub(super) struct ViewEntry {
    pub(super) value: &'static str,
    pub(super) label: String,
    pub(super) count: Option<i64>,
    pub(super) link: String,
    pub(super) is_on: bool,
}

#[derive(Serialize)]
pub(super) struct ShownRow {
    pub(super) id: String,
    pub(super) link: String,
    pub(super) is_on: bool,
    pub(super) avatar: Option<String>,
    pub(super) initial: String,
    /// The colour of its status: `ok`, `warn`, `info`, `bad`, `lost`, `off`.
    pub(super) tone: &'static str,
    pub(super) name: String,
    pub(super) age: String,
    pub(super) created: String,
    pub(super) is_breached: bool,
    pub(super) subject: String,
    /// The server of the network it comes from; empty when there is nothing to say.
    pub(super) origin: String,
    pub(super) status: String,
    pub(super) priority: Option<String>,
}

impl ShownRow {
    /// `is_on`: the one opened.
    pub(super) fn of(
        row: Row,
        is_on: bool,
        is_breached: bool,
        link: String,
        (zone, origins): (&Tz, &NetworkOrigins),
    ) -> Self {
        let subject = [row.ticket_type_label.as_deref(), row.reason.as_deref()];
        let subject = subject.into_iter().flatten();
        Self {
            link,
            is_on,
            initial: initial(&row.username),
            tone: tone_of(&row.status),
            name: format!("@{}", row.username),
            age: age(row.last_member_message_at.or(row.created_at)),
            created: row
                .created_at
                .map(|at| date_and_time(&at, zone))
                .unwrap_or_default(),
            is_breached,
            subject: subject
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            origin: origins.name_of(row.origin_guild_id.as_deref()),
            status: status_label(&row.status),
            priority: match row.priority.as_deref() {
                Some("URGENT") => Some(text("th_priority_urgent")),
                Some("HIGH") => Some(text("th_priority_high")),
                _ => None,
            },
            avatar: row
                .user_avatar
                .filter(|url| url.starts_with(DISCORD_IMAGES)),
            id: row.id,
        }
    }
}

pub(super) fn is_breached(row: &Row) -> bool {
    row.sla.as_ref().and_then(|sla| sla.worst.as_deref()) == Some("breached")
}
