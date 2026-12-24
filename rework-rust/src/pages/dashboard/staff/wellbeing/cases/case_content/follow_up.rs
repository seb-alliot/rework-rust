//! Who follows a case, and when the cell looks at it again.
use chrono_tz::Tz;
use runique::prelude::*;

use pages_core::dashboard::shared::{
    people::shown_members::ShownMember, writing::translated_texts::text_with,
};

/// Days offered in one click for the next look at a case.
const REVIEW_IN_DAYS: [u64; 3] = [3, 7, 30];

#[derive(Serialize)]
pub(super) struct Member {
    pub(super) id: String,
    pub(super) name: String,
}

#[derive(Serialize)]
pub(super) struct FollowUp {
    pub(super) assignee: Option<ShownMember>,
    /// The cell without the member the case is about.
    pub(super) candidates: Vec<Member>,
    /// The viewer, who takes the case in one click unless it is about them.
    pub(super) takes: Option<String>,
    /// The day the cell looks at it again, as a date field takes it.
    pub(super) review: String,
    pub(super) shortcuts: Vec<Shortcut>,
}

#[derive(Serialize)]
pub struct Shortcut {
    /// That day in the server's timezone, as a date field takes it.
    date: String,
    pub(super) label: String,
}

/// The days offered in one click for the next look at a case.
pub fn review_shortcuts(zone: &Tz) -> Vec<Shortcut> {
    let today = Utc::now().with_timezone(zone).date_naive();
    REVIEW_IN_DAYS
        .into_iter()
        .map(|days| Shortcut {
            date: (today + chrono::Days::new(days)).to_string(),
            label: text_with("wb_review_in_days", &[("days", &days.to_string())]),
        })
        .collect()
}
