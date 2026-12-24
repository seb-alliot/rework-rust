//! What the bot counts of the tickets over a period.
use runique::prelude::*;

/// `/tickets/stats`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Stats {
    pub(super) window: Window,
    pub(super) daily: Daily,
    pub(super) previous: Previous,
    pub(super) volume: Volume,
    pub(super) first_response: Delay,
    pub(super) resolution: Delay,
    pub(super) sla: Sla,
    pub(super) satisfaction: Satisfaction,
    pub(super) backlog: Backlog,
    pub(super) unanswered: Unanswered,
    pub(super) agents: Vec<Agent>,
    pub(super) by_type: Vec<ByType>,
    pub(super) by_tag: Vec<ByTag>,
}

#[derive(Deserialize)]
pub(super) struct Window {
    pub(super) from: String,
    pub(super) to: String,
}

#[derive(Deserialize)]
pub(super) struct Daily {
    pub(super) dates: Vec<String>,
    pub(super) current: DailySeries,
    pub(super) previous: DailySeries,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DailySeries {
    pub(super) created: Vec<f64>,
    pub(super) closed: Vec<f64>,
    pub(super) first_response: Vec<Option<f64>>,
    pub(super) resolution: Vec<Option<f64>>,
    pub(super) satisfaction: Vec<Option<f64>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Previous {
    pub(super) created: f64,
    pub(super) closed: f64,
    pub(super) first_response_median: Option<f64>,
    pub(super) resolution_median: Option<f64>,
    pub(super) satisfaction: Option<f64>,
}

#[derive(Deserialize)]
pub(super) struct Volume {
    pub(super) created: f64,
    pub(super) closed: f64,
}

/// In minutes.
#[derive(Deserialize)]
pub(super) struct Delay {
    pub(super) median: Option<f64>,
    pub(super) p90: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sla {
    pub(super) configured: bool,
    pub(super) first_response_met: Option<f64>,
    pub(super) resolution_met: Option<f64>,
}

#[derive(Deserialize)]
pub(super) struct Satisfaction {
    pub(super) average: Option<f64>,
    pub(super) count: i64,
    pub(super) distribution: Vec<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Backlog {
    pub(super) active: i64,
    pub(super) unassigned: i64,
    pub(super) waiting_staff: i64,
    pub(super) breached: i64,
    pub(super) oldest_active_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub(super) struct Unanswered {
    pub(super) tickets: i64,
    pub(super) reminders: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Agent {
    pub(super) user_id: String,
    pub(super) name: String,
    pub(super) handled: i64,
    pub(super) closed: i64,
    pub(super) first_response: Delay,
    pub(super) resolution: Delay,
    pub(super) rating: Option<f64>,
    pub(super) ratings: i64,
    pub(super) open_now: i64,
    pub(super) unanswered: i64,
}

#[derive(Deserialize)]
pub(super) struct ByType {
    pub(super) label: String,
    pub(super) count: i64,
    pub(super) resolution: Delay,
}

#[derive(Deserialize)]
pub(super) struct ByTag {
    pub(super) tag: String,
    pub(super) count: i64,
}
