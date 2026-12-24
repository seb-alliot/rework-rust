//! What the bot answers about the commands.
use runique::prelude::*;

/// What the bot answers to `/analytics/commands/stats`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) totals: Totals,
    pub(super) daily: Vec<Daily>,
    pub(super) commands: Vec<Command>,
    pub(super) top_users: Vec<User>,
    pub(super) unused: Vec<String>,
    pub(super) all_time: Option<Vec<Ever>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Totals {
    pub(super) uses: f64,
    pub(super) previous_uses: f64,
    pub(super) users: f64,
    pub(super) previous_users: f64,
    pub(super) commands: f64,
    pub(super) error_rate: Option<f64>,
    pub(super) avg_ms: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Daily {
    pub(super) date_key: String,
    pub(super) uses: f64,
    pub(super) previous: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Command {
    pub(super) name: String,
    pub(super) uses: f64,
    pub(super) previous: f64,
    pub(super) users: f64,
    pub(super) share: f64,
    pub(super) error_rate: Option<f64>,
    pub(super) avg_ms: Option<f64>,
    pub(super) spark: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct User {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) uses: f64,
    pub(super) commands: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Ever {
    pub(super) name: String,
    pub(super) count: f64,
}
