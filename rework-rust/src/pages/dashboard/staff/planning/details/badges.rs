//! The badges of an item: its priority, where it stands, who comes.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::text;

#[derive(Serialize)]
pub(super) struct Badge {
    pub(super) label: String,
    pub(super) tone: &'static str,
}

impl Badge {
    pub(super) fn of(name: &str, tone: &'static str) -> Self {
        Self {
            label: text(name),
            tone,
        }
    }
}

pub fn priority(value: &str) -> (&'static str, &'static str) {
    match value {
        "HIGH" => ("planning_priority_high", "danger"),
        "LOW" => ("planning_priority_low", "neutral"),
        _ => ("planning_priority_medium", "warning"),
    }
}

pub(super) fn meeting_status(status: &str) -> Badge {
    match status {
        "SCHEDULED" => Badge::of("meetings_status_scheduled", "primary"),
        "IN_PROGRESS" => Badge::of("meetings_status_in_progress", "warning"),
        "COMPLETED" => Badge::of("meetings_status_completed", "success"),
        _ => Badge::of("meetings_status_cancelled", "danger"),
    }
}

pub(super) fn presence_status(status: &str) -> Badge {
    match status {
        "PRESENT" => Badge::of("meetings_presence_present", "success"),
        "EXCUSED" => Badge::of("meetings_presence_excused", "warning"),
        "ABSENT_CHECKED" => Badge::of("planning_presence_excused_checked", "warning"),
        _ => Badge::of("meetings_presence_absent", "danger"),
    }
}
