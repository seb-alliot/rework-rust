//! The channels measured, and the alerts raised.
use runique::prelude::*;

use forms_channels_management::{JudgedChannel, Limits, ResolvedAlert};
use tools::writing::translated_texts::{number, text_with};

/// The states of a channel: their name in the answer, their text, icon and tone.
pub(super) const STATES: [(&str, &str, &str, &str); 4] = [
    (
        "HEALTHY",
        "channel_health_status_healthy",
        "check-circle",
        "success",
    ),
    (
        "OVERLOADED",
        "channel_health_status_overloaded",
        "alert-triangle",
        "danger",
    ),
    (
        "UNDERUSED",
        "channel_health_status_underused",
        "alert-circle",
        "warning",
    ),
    ("DEAD", "channel_health_status_dead", "x-circle", "neutral"),
];

pub(super) const ALERTS: [(&str, &str); 5] = [
    ("SPLIT_SUGGESTED", "channel_health_alert_split_suggested"),
    ("SPLIT_AUTO", "channel_health_alert_split_auto"),
    (
        "ARCHIVE_SUGGESTED",
        "channel_health_alert_archive_suggested",
    ),
    ("ARCHIVE_AUTO", "channel_health_alert_archive_auto"),
    ("MERGE_SUGGESTED", "channel_health_alert_merge_suggested"),
];

pub(super) const OUTCOMES: [(&str, &str, &str); 4] = [
    ("PENDING", "channel_health_alert_status_pending", "warning"),
    ("APPLIED", "channel_health_alert_status_applied", "success"),
    (
        "DISMISSED",
        "channel_health_alert_status_dismissed",
        "neutral",
    ),
    ("EXPIRED", "channel_health_alert_status_expired", "neutral"),
];

#[derive(Serialize)]
pub(super) struct Tiles {
    period: String,
    overload: String,
    underused: String,
    dead: String,
    users: String,
}

#[derive(Serialize)]
pub(super) struct Overview {
    pub(super) form: JudgedChannel,
    /// Where a channel is split or archived, the word added.
    pub(super) action: String,
    pub(super) is_on: bool,
    pub(super) config: String,
    pub(super) has_failed: bool,
    pub(super) counts: Vec<Count>,
    pub(super) channels: Option<Vec<Channel>>,
}

#[derive(Serialize)]
pub(super) struct Count {
    pub(super) label: String,
    pub(super) icon: &'static str,
    pub(super) tone: &'static str,
    pub(super) count: String,
}

#[derive(Serialize)]
pub(super) struct Channel {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) sheet: Option<String>,
    pub(super) state: String,
    pub(super) tone: &'static str,
    pub(super) a_day: String,
    pub(super) users: String,
    pub(super) messages: String,
    pub(super) trend: &'static str,
    pub(super) confidence: String,
    pub(super) may_split: bool,
    pub(super) may_archive: bool,
}

#[derive(Serialize)]
pub(super) struct Alerts {
    pub(super) form: ResolvedAlert,
    /// Where an alert is resolved, its id added.
    pub(super) action: String,
    pub(super) title: String,
    pub(super) pending: Vec<Raised>,
    pub(super) history: Vec<Raised>,
    /// Where a channel is taken out of the archives.
    pub(super) restore: String,
    pub(super) archives: Vec<Archived>,
    pub(super) archive_form: JudgedChannel,
}

#[derive(Serialize)]
pub(super) struct Archived {
    pub(super) id: String,
    pub(super) channel: String,
    pub(super) sheet: Option<String>,
    pub(super) date: String,
}

#[derive(Serialize)]
pub(super) struct Raised {
    pub(super) id: String,
    pub(super) channel: String,
    pub(super) sheet: Option<String>,
    pub(super) kind: String,
    pub(super) reason: Option<String>,
    pub(super) confidence: String,
    pub(super) facts: Vec<String>,
    pub(super) status: String,
    pub(super) tone: &'static str,
    pub(super) date: String,
}

impl Tiles {
    pub(super) fn of(limits: Limits) -> Self {
        let count = |name: &str, count: i32| text_with(name, &[("count", &number(count.into()))]);
        Self {
            period: text_with(
                "ch_presets_days",
                &[("days", &limits.analysis_period_days.to_string())],
            ),
            overload: count("ch_presets_msg_per_day", limits.overload_msg_per_hour),
            underused: count("ch_presets_msg_per_day", limits.underused_msg_per_day),
            dead: count("ch_presets_msg_per_week", limits.dead_msg_per_week),
            users: text_with(
                "ch_presets_users_note",
                &[
                    ("overload", &limits.overload_unique_users.to_string()),
                    ("underused", &limits.underused_unique_users.to_string()),
                ],
            ),
        }
    }
}

pub(super) fn percent_of(confidence: f64) -> String {
    format!("{confidence:.0}%")
}
