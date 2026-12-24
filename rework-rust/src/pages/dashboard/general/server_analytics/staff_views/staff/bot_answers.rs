//! What the bot answers about the staff.
use runique::prelude::*;

/// What the old `/analytics` says of the staff.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Legacy {
    pub(super) staff: Option<Team>,
    pub(super) staff_performance: Option<Vec<Performer>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Team {
    pub(super) leaderboard: Vec<Leader>,
    pub(super) active_absences: Option<f64>,
    pub(super) total_staff: Option<f64>,
    pub(super) meetings: Option<f64>,
    pub(super) avg_meeting_attendance: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Leader {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) grade: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) messages: f64,
    pub(super) voice_minutes: f64,
    pub(super) score: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Performer {
    pub(super) user_id: String,
    pub(super) username: Option<String>,
    pub(super) display_name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) report_rate: f64,
    pub(super) sanctions_count: Option<f64>,
    pub(super) reports_count: Option<f64>,
    pub(super) warns: Option<f64>,
    pub(super) bans: Option<f64>,
}

/// `/analytics/insights/staff`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct TicketsAnswer {
    pub(super) timezone: String,
    pub(super) measured_since: bool,
    pub(super) tickets: Tickets,
    pub(super) staff: Vec<Handler>,
    /// By day from Monday, then by hour.
    pub(super) coverage: Vec<Vec<Slot>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Tickets {
    pub(super) opened: f64,
    pub(super) previous_opened: f64,
    pub(super) first_response_median_sec: Option<f64>,
    pub(super) previous_first_response_median_sec: Option<f64>,
    pub(super) within1h: Option<f64>,
    pub(super) resolution_median_sec: Option<f64>,
    pub(super) previous_resolution_median_sec: Option<f64>,
    pub(super) unresolved: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Handler {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) claimed: f64,
    pub(super) closed: f64,
    pub(super) first_response_median_sec: Option<f64>,
    pub(super) share: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Slot {
    pub(super) opened: f64,
    pub(super) median_sec: Option<f64>,
}
