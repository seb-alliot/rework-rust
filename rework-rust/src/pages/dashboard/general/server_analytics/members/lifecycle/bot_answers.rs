//! What the bot answers about the lifecycle of the members.
use std::collections::HashMap;

use runique::prelude::*;

/// What the bot answers to `/analytics/audience/lifecycle`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) as_of: String,
    pub(super) prev_as_of: String,
    pub(super) channel_ignored: bool,
    pub(super) counts: HashMap<String, f64>,
    pub(super) prev_counts: HashMap<String, f64>,
    pub(super) transitions: Vec<Transition>,
    pub(super) lists: HashMap<String, Vec<Member>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Transition {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Member {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) last_active: Option<String>,
    pub(super) recent_days: f64,
    pub(super) previous_days: f64,
    pub(super) joined_at: Option<String>,
    pub(super) server_tag: Option<TagAnswer>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct TagAnswer {
    pub(super) tag: String,
    pub(super) badge_url: Option<String>,
}
