//! What this page answers, as sent in JSON.

use crate::ShownSuggestion;
use runique::prelude::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMessageLabels<'a> {
    pub locale: &'a str,
    pub title: String,
    pub status_field: String,
    pub votes_field: String,
    pub final_votes_field: String,
    pub votes_value: String,
    pub response_field: String,
    pub no_response: String,
    pub category_field: String,
    pub vote_up: String,
    pub vote_down: String,
    pub footer: String,
    pub status: ShownMessageLabelStatus,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMessageLabelStatus {
    #[serde(rename = "PENDING")]
    pub pending: String,
    #[serde(rename = "APPROVED")]
    pub approved: String,
    #[serde(rename = "IN_PROGRESS")]
    pub in_progress: String,
    #[serde(rename = "REJECTED")]
    pub rejected: String,
    #[serde(rename = "IMPLEMENTED")]
    pub implemented: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewAnswer<'a> {
    pub config: OwnSettings<'a>,
    pub stats: OverviewStats,
    pub queue_truncated: bool,
    pub queue: Vec<ShownSuggestion>,
    pub category_stats: Vec<ListedCategory<'a>>,
    pub message_labels: ShownMessageLabels<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewStats {
    pub pending: i64,
    pub stale_pending: i64,
    pub created_recent: i64,
    pub resolved_recent: i64,
    pub acceptance_rate: Option<f64>,
    pub avg_response_hours: Option<f64>,
    pub last_created_at: Option<String>,
}

#[derive(Serialize)]
pub struct ListedCategory<'a> {
    pub category: Option<&'a str>,
    pub total: i64,
    pub pending: i64,
    pub accepted: i64,
}

/// The settings of the server; the usual ones when it never saved any.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnSettings<'a> {
    pub channel_id: Option<String>,
    pub require_comment: bool,
    pub vote_while_approved: bool,
    pub allowed_role_ids: &'a [String],
    pub cooldown_minutes: i32,
    pub min_account_age_days: i32,
    pub min_member_days: i32,
    pub notify_author: bool,
    pub create_thread: bool,
    pub vote_threshold: Option<i32>,
    pub pin_at_threshold: bool,
    pub reward_xp: i32,
    pub reward_coins: i32,
    pub categories: &'a [String],
    pub show_voters: bool,
    pub voters_for_moderators: bool,
}
