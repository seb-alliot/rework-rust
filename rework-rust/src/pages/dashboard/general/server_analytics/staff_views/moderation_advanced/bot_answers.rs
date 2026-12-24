//! What the bot answers about the advanced reading of the moderation.
use runique::prelude::*;

/// `/analytics/advanced?section=moderation`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) pressure: Vec<Week>,
    pub(super) recidivism: Recidivism,
    pub(super) moderator_load: Vec<Load>,
    pub(super) hot_hours: Vec<Hour>,
    pub(super) account_age_buckets: HashMap<String, f64>,
    pub(super) toxic_sources: Vec<Source>,
    pub(super) cleanable_bans: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Week {
    pub(super) week: String,
    pub(super) per1000: f64,
    pub(super) sanctions: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Recidivism {
    pub(super) first_warned: f64,
    pub(super) recidivists: f64,
    pub(super) rate: Option<f64>,
    pub(super) avg_days_to_next: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Load {
    pub(super) user_id: String,
    pub(super) tag: Option<String>,
    pub(super) count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Hour {
    pub(super) dow: f64,
    pub(super) hour: f64,
    pub(super) count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Source {
    pub(super) invite_code: String,
    pub(super) invited: f64,
    pub(super) sanctioned: f64,
    pub(super) rate_pct: f64,
}
