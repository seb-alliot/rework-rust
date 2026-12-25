//! What the bot answers about the boosts.
use runique::prelude::*;

/// What the bot answers to `/analytics/boosts`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) boost_count: f64,
    pub(super) tier: f64,
    pub(super) booster_count: f64,
    pub(super) started: f64,
    pub(super) stopped: f64,
    pub(super) avg_current_days: Option<f64>,
    pub(super) avg_ended_days: Option<f64>,
    pub(super) series: Vec<Point>,
    pub(super) boosters: Vec<Booster>,
    pub(super) former_boosters: Vec<Former>,
    pub(super) events: Vec<Event>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Point {
    pub(super) date: String,
    pub(super) boost_count: Option<f64>,
    pub(super) booster_count: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Booster {
    pub(super) user_id: String,
    pub(super) since: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Former {
    pub(super) user_id: String,
    pub(super) since: Option<String>,
    pub(super) ended_at: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Event {
    pub(super) user_id: String,
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) at: String,
    pub(super) since: Option<String>,
}
