//! What the profile of a member answers.
use runique::prelude::*;

/// `/api/public/profile/{id}`; what a private profile hides is null.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Profile {
    pub(super) username: Option<String>,
    pub(super) display_name: Option<String>,
    pub(super) avatar: Option<String>,
    pub(super) banner: Option<String>,
    pub(super) bio: Option<String>,
    #[serde(default)]
    pub(super) is_private: bool,
    #[serde(default)]
    pub(super) roles: Vec<Role>,
    pub(super) account_created_at: Option<DateTime<Utc>>,
    pub(super) guild_joined_at: Option<DateTime<Utc>>,
    pub(super) last_seen_at: Option<DateTime<Utc>>,
    pub(super) message_count: Option<i64>,
    pub(super) voice_time_seconds: Option<f64>,
    #[serde(default)]
    pub(super) event_participations: Vec<Participation>,
    pub(super) boosting_since: Option<DateTime<Utc>>,
    pub(super) boost: Option<Boost>,
}

#[derive(Deserialize)]
pub(super) struct Role {
    pub(super) name: String,
}

#[derive(Deserialize)]
pub(super) struct Participation {
    #[serde(default)]
    pub(super) title: String,
    #[serde(rename = "type", default)]
    pub(super) kind: String,
    pub(super) date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub(super) score: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Boost {
    pub(super) boosting_since: Option<DateTime<Utc>>,
    pub(super) total_days: Option<i64>,
}
