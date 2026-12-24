//! What the bot answers about the alerts and the reports.
use runique::prelude::*;

/// `/analytics/alerts`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct AlertsAnswer {
    pub(super) rules: Vec<Rule>,
    pub(super) events: Vec<Event>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Rule {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) metric: String,
    pub(super) condition: String,
    pub(super) threshold: f64,
    pub(super) window: String,
    pub(super) channel_id: Option<String>,
    pub(super) notify_channel_id: Option<String>,
    pub(super) notify_user_ids: Vec<String>,
    pub(super) enabled: bool,
    pub(super) cooldown_hours: f64,
    pub(super) last_triggered_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Event {
    pub(super) rule_id: String,
    pub(super) value: f64,
    pub(super) baseline: Option<f64>,
    pub(super) delivered: bool,
    pub(super) triggered_at: String,
}

/// `/analytics/reports`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ReportsAnswer {
    pub(super) schedules: Vec<Schedule>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Schedule {
    pub(super) id: String,
    pub(super) frequency: String,
    pub(super) weekday: i64,
    pub(super) month_day: i64,
    pub(super) hour: i64,
    pub(super) channel_id: Option<String>,
    pub(super) user_ids: Vec<String>,
    pub(super) sections: Vec<String>,
    pub(super) enabled: bool,
    pub(super) next_run_at: Option<String>,
}

/// A choice of a plain select.
#[derive(Serialize)]
pub(super) struct Named {
    pub(super) id: String,
    pub(super) label: String,
}
