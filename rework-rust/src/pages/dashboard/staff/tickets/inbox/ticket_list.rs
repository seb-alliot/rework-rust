//! The views of the inbox and the tickets they list.
use runique::prelude::*;

use crate::inbox::bot_answers::Row;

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
    pub(super) status: String,
    pub(super) priority: Option<String>,
}

pub(super) fn is_breached(row: &Row) -> bool {
    row.sla.as_ref().and_then(|sla| sla.worst.as_deref()) == Some("breached")
}
