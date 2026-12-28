//! What this page answers, as sent in JSON.
use runique::prelude::Serialize;
use std::borrow::Cow;

use super::{
    days,
    members::MemberMoved,
    sanctions::ShownSanction,
    team::{CandidatesAt, Leader, Performance},
};
use crate::headcount::live_counts::ShownLiveCounts;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPeriodSummary<'a> {
    pub period: i64,
    pub timezone: &'a str,
    pub live: ShownLiveCounts,
    pub totals: ShownPeriodSummaryTotals,
    pub daily_trend: &'a [days::Point],
    pub top_inviters: Vec<TopInviter<'a>>,
    pub top_moderators: Vec<TopModerator<'a>>,
    pub top_sanctioned_members: Vec<TopSanctioned<'a>>,
    pub recent_sanctions: Vec<ShownSanction<'a>>,
    pub moderation: ShownPeriodSummaryModeration<'a>,
    pub staff: ShownPeriodSummaryStaff<'a>,
    pub recruitment_pipeline: Vec<CandidatesAt>,
    pub staff_performance: Vec<Performance<'a>>,
    pub recent_joins: &'a [MemberMoved],
    pub recent_leaves: &'a [MemberMoved],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopInviter<'a> {
    pub inviter_id: &'a str,
    pub tag: Cow<'a, str>,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopModerator<'a> {
    pub user_id: &'a str,
    pub moderator_tag: Cow<'a, str>,
    pub count: usize,
    pub avatar_url: Option<&'a str>,
}

/// Their identifier goes under two names, as the bot writes it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopSanctioned<'a> {
    pub user_id: &'a str,
    pub target_user_id: &'a str,
    pub target_tag: Cow<'a, str>,
    pub count: usize,
    pub avatar_url: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPeriodSummaryStaff<'a> {
    pub leaderboard: Vec<Leader<'a>>,
    pub active_absences: u64,
    pub total_staff: usize,
    pub meetings: usize,
    pub avg_meeting_attendance: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPeriodSummaryModeration<'a> {
    pub totals: ShownPeriodSummaryModerationTotals,
    pub recent_sanctions: Vec<ShownSanction<'a>>,
    pub active_sanctions: u64,
}

#[derive(Serialize)]
pub struct ShownPeriodSummaryModerationTotals {
    pub warns: usize,
    pub kicks: usize,
    pub bans: usize,
    pub timeouts: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPeriodSummaryTotals {
    pub messages: i64,
    pub voice_minutes: i64,
    pub joins: i64,
    pub leaves: i64,
    pub net_growth: i64,
    pub active_days: usize,
    pub sanctions: usize,
    pub warns: usize,
    pub kicks: usize,
    pub bans: usize,
    pub timeouts: usize,
    pub retention_rate: i64,
    pub active_absences: u64,
    pub total_staff: usize,
    pub inactive_members: i64,
    pub avg_tenure_days: i64,
    pub avg_meeting_attendance: f64,
    pub messages_trend: i64,
}
