//! What the bot answers about the silent members.
use std::collections::HashMap;

use runique::prelude::*;

/// What the bot answers to `/ghost-members`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct OverviewAnswer {
    pub(super) distribution: Distribution,
    pub(super) config: Option<Config>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Distribution {
    pub(super) counts: HashMap<String, f64>,
    pub(super) total: f64,
    pub(super) last_computed_at: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Config {
    pub(super) enabled: bool,
    pub(super) inactive_days: i64,
    pub(super) spectator_window_days: i64,
    pub(super) grace_period_days: i64,
    pub(super) protect_staff: bool,
    pub(super) protect_boosters: bool,
    pub(super) protected_role_ids: Vec<String>,
    pub(super) max_prune_batch: i64,
    pub(super) prune_reason: String,
}

/// What the bot answers to `/ghost-members/members`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct MembersAnswer {
    pub(super) members: Vec<MemberAnswer>,
    pub(super) total: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct MemberAnswer {
    pub(super) user_id: String,
    pub(super) username: String,
    pub(super) display_name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) status: String,
    pub(super) last_message_at: Option<String>,
    pub(super) last_silent_activity_at: Option<String>,
    pub(super) message_count: i64,
    pub(super) voice_time_seconds: f64,
    pub(super) protections: Vec<String>,
}

/// What the bot answers to `/ghost-members/runs`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct RunsAnswer {
    pub(super) runs: Vec<RunAnswer>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct RunAnswer {
    pub(super) executed_by_name: String,
    pub(super) status: String,
    pub(super) total_targeted: i64,
    pub(super) success_count: i64,
    pub(super) started_at: String,
}
