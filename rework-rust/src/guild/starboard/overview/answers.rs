//! What this page answers, as sent in JSON.

use crate::ShownEntry;
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use std::borrow::Cow;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMessageLabels<'a> {
    pub locale: &'a str,
    pub jump_button: Cow<'a, str>,
    pub footer_votes: Cow<'a, str>,
    pub attachments_field: Cow<'a, str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewAnswer<'a> {
    pub config: Value,
    pub stats: OverviewStats,
    pub top_entries: Vec<ShownEntry>,
    pub channel_stats: Vec<ListedChannel<'a>>,
    pub top_authors: Vec<RankedAuthor<'a>>,
    pub health: Value,
    pub message_labels: ShownMessageLabels<'a>,
    pub unmanageable_tier_role_ids: Vec<&'a str>,
    pub blocked_members: Vec<BlockedMember<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewStats {
    pub posted_recent: i64,
    pub avg_peak_recent: Option<f64>,
    pub best_peak_recent: Option<i32>,
    pub on_board: i64,
    pub last_posted_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedMember<'a> {
    pub user_id: &'a str,
    pub name: Option<&'a str>,
    pub avatar_url: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedAuthor<'a> {
    pub author_id: &'a str,
    pub name: Option<&'a str>,
    pub avatar_url: Option<&'a str>,
    pub count: i64,
    pub best_score: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedChannel<'a> {
    pub channel_id: &'a str,
    pub count: i64,
}
