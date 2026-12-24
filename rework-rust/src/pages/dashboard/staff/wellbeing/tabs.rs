//! The tabs of the cell, as the member's place in it opens them.
use runique::prelude::*;

use super::saved::Status;
use pages_core::dashboard::shared::writing::translated_texts::{number, text};

pub const CASES: &str = "cases";
pub const PROFILES: &str = "profiles";
pub const ACCESS: &str = "access";
pub const SETTINGS: &str = "settings";

/// As `components/actions/tabs.html` takes it.
#[derive(Serialize)]
pub struct Tab {
    pub id: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub count: Option<String>,
}

/// What waits in the tabs that count it.
pub struct Waiting {
    pub active_cases: usize,
    pub resources: usize,
    pub access_requests: usize,
}

pub fn open_to(status: &Status, waiting: &Waiting) -> Vec<Tab> {
    let on = status.enabled;
    let in_cell = on && status.is_team_member;
    let reads_log = on && (status.is_team_member || status.is_director);
    let counted = |count: usize| (count > 0).then(|| number(count as i64));
    let cases = if on && status.has_case_access {
        counted(waiting.active_cases)
    } else {
        None
    };
    [
        (in_cell, PROFILES, "wb_tab_profiles", "sticky-note", None),
        (true, CASES, "wb_tab_cases", "folder", cases),
        (reads_log, "stats", "wb_tab_stats", "bar-chart-3", None),
        (
            in_cell,
            "resources",
            "wb_tab_resources",
            "heart",
            counted(waiting.resources),
        ),
        (
            in_cell,
            "custom",
            "wb_tab_custom",
            "sliders-horizontal",
            None,
        ),
        (
            reads_log,
            ACCESS,
            "wb_tab_access",
            "eye",
            counted(waiting.access_requests),
        ),
        (
            status.can_configure,
            SETTINGS,
            "wb_tab_settings",
            "settings",
            None,
        ),
    ]
    .into_iter()
    .filter(|(is_open, ..)| *is_open)
    .map(|(_, id, label, icon, count)| Tab {
        id,
        label: text(label),
        icon,
        count,
    })
    .collect()
}

/// The tab a member arrives on: the cell on the people it follows, unless a link
/// leads to a case; a link to someone's file opens it. The page comes back on
/// the tab it names after a change the other tabs must show.
pub fn arrival_tab(
    status: &Status,
    tabs: &[Tab],
    asks_case: bool,
    asks_profile: bool,
    asked: Option<&str>,
) -> &'static str {
    let named = tabs.iter().find(|tab| Some(tab.id) == asked);
    if let Some(tab) = named.filter(|_| !asks_case && !asks_profile) {
        return tab.id;
    }
    let wanted = if asks_profile || (status.is_team_member && !asks_case) {
        PROFILES
    } else {
        CASES
    };
    if tabs.iter().any(|tab| tab.id == wanted) {
        wanted
    } else {
        CASES
    }
}
