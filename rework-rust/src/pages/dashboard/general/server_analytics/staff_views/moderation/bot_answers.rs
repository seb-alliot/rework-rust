//! What the bot answers about the moderation.
use runique::prelude::*;

/// What the old `/analytics` says of the moderation.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Legacy {
    pub(super) totals: Option<Totals>,
    pub(super) moderation: Option<Standing>,
    pub(super) top_moderators: Vec<TopModerator>,
    pub(super) top_sanctioned_members: Vec<TopSanctioned>,
    pub(super) recent_sanctions: Vec<Sanction>,
    pub(super) daily_trend: Vec<Day>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Totals {
    pub(super) sanctions: Option<f64>,
    pub(super) warns: Option<f64>,
    pub(super) kicks: Option<f64>,
    pub(super) bans: Option<f64>,
    pub(super) timeouts: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Standing {
    pub(super) active_sanctions: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct TopModerator {
    pub(super) user_id: String,
    pub(super) moderator_tag: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct TopSanctioned {
    pub(super) target_user_id: String,
    pub(super) target_tag: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Sanction {
    pub(super) target_user_id: String,
    pub(super) target_tag: Option<String>,
    pub(super) target_avatar_url: Option<String>,
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) reason: Option<String>,
    pub(super) moderator_user_id: String,
    pub(super) moderator_tag: Option<String>,
    pub(super) moderator_avatar_url: Option<String>,
    pub(super) created_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) sanctions: Option<f64>,
}

/// `/analytics/insights/moderation`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct TrendsAnswer {
    pub(super) total: f64,
    pub(super) previous_total: f64,
    pub(super) by_type: ByType,
    pub(super) moderators: Vec<Moderator>,
    pub(super) recidivism: Recidivism,
    pub(super) report_delay: Delay,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct ByType {
    pub(super) dates: Vec<String>,
    pub(super) series: Vec<TypeSeries>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct TypeSeries {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) values: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Moderator {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) count: f64,
    pub(super) previous: f64,
    pub(super) types: HashMap<String, f64>,
    pub(super) share: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Recidivism {
    pub(super) sanctioned: f64,
    pub(super) rate: Option<f64>,
    pub(super) previous_rate: Option<f64>,
    pub(super) offenders: Vec<Offender>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Offender {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) count: f64,
    pub(super) last: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Delay {
    pub(super) reports: f64,
    pub(super) median_sec: Option<f64>,
}
