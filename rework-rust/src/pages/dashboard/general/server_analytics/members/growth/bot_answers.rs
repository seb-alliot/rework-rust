//! What the bot answers about who comes and who leaves.
use runique::prelude::*;

use server_analytics_frame::answers::Compared;

/// What `/analytics/activity` says of the arrivals.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Activity {
    pub(super) kpis: Option<Kpis>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Kpis {
    pub(super) net_joins: Compared,
    pub(super) joined: f64,
    pub(super) left: f64,
    pub(super) member_count: Option<i64>,
}

/// What the old `/analytics` says of the growth.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Legacy {
    pub(super) totals: Option<Totals>,
    pub(super) daily_trend: Vec<Day>,
    pub(super) top_inviters: Vec<Inviter>,
    pub(super) recruitment_pipeline: Vec<Stage>,
    pub(super) recent_joins: Vec<Recent>,
    pub(super) recent_leaves: Vec<Recent>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Totals {
    pub(super) retention_rate: Option<f64>,
    pub(super) avg_tenure_days: Option<f64>,
    pub(super) inactive_members: Option<f64>,
    pub(super) net_growth: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) members_joined: Option<f64>,
    pub(super) members_left: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Inviter {
    pub(super) inviter_id: Option<String>,
    pub(super) tag: Option<String>,
    pub(super) count: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Stage {
    pub(super) status: String,
    pub(super) count: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Recent {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) date: Option<String>,
}

/// `/analytics/insights/growth`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct InsightsAnswer {
    pub(super) departures: Departures,
    pub(super) quick_leave: QuickLeave,
    pub(super) sources: Sources,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Departures {
    pub(super) total: f64,
    pub(super) unknown_tenure: f64,
    pub(super) by_tenure: Vec<Bucket>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Bucket {
    pub(super) key: String,
    pub(super) count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct QuickLeave {
    pub(super) joined: f64,
    pub(super) rate: Option<f64>,
    pub(super) previous_rate: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Sources {
    pub(super) dates: Vec<String>,
    pub(super) groups: Vec<Source>,
    pub(super) other: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Source {
    pub(super) key: String,
    pub(super) kind: String,
    pub(super) label: Option<String>,
    pub(super) values: Vec<f64>,
}
