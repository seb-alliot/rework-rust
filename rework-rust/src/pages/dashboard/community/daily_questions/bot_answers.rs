//! What `/daily-questions` answers.
use runique::prelude::*;

#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) series: Vec<Series>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Series {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) channel_id: String,
    pub(super) enabled: bool,
    pub(super) interval_hours: i64,
    pub(super) reveal_after_hours: i64,
    pub(super) reward_coins: i64,
    pub(super) reward_xp: i64,
    pub(super) reward_clan_points: i64,
    pub(super) allow_member_submissions: bool,
    pub(super) next_run_at: DateTime<Utc>,
    pub(super) questions: Vec<Question>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Question {
    pub(super) id: String,
    pub(super) prompt: String,
    pub(super) choices: Vec<String>,
    pub(super) answers: Vec<String>,
    pub(super) status: String,
    pub(super) author_name: Option<String>,
    pub(super) response_count: i64,
}
