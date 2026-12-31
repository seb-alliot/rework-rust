//! What the bot answers at `/invitations` and `/invitations/{code}`.
use std::collections::HashMap;

use runique::{
    chrono::{DateTime, Utc},
    prelude::*,
};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Listed {
    pub invitations: Vec<Invite>,
    pub suspended_inviters: Vec<SuspendedInviter>,
    pub invite_usage: Vec<InviteUsage>,
    pub inviter_usage: Vec<InviterUsage>,
    pub summary: Summary,
}

#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Invite {
    pub code: String,
    pub inviter_id: Option<String>,
    pub inviter_tag: Option<String>,
    pub source_label: Option<String>,
    pub uses: i64,
    pub max_uses: Option<i64>,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
    pub is_deleted: bool,
    pub is_suspended: bool,
    pub is_temporary: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SuspendedInviter {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub reason: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

/// Prisma's `groupBy`: `_count` and `_max`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Counts {
    #[serde(rename = "_all")]
    pub all: i64,
    #[serde(rename = "leftAt")]
    pub left: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Latest {
    #[serde(rename = "joinedAt")]
    pub joined_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct InviteUsage {
    pub invite_code: Option<String>,
    #[serde(rename = "_count")]
    pub count: Counts,
    #[serde(rename = "_max")]
    pub max: Latest,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct InviterUsage {
    pub inviter_id: String,
    pub inviter_tag: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(rename = "_count")]
    pub count: Counts,
    #[serde(rename = "_max")]
    pub max: Latest,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Summary {
    pub total_joined: i64,
    pub total_left: i64,
}

/// The tag of the server, from `/analytics/members/overview`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct MemberOverview {
    pub tag: Option<Tag>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Tag {
    pub holders: i64,
    pub gained: i64,
    pub unknown_joins: i64,
    /// In percent, one decimal.
    pub unknown_share: Option<f64>,
    pub days_measured: i64,
}

// ── One invitation ─────────────────────────────────────────────────────────

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Details {
    pub invite: Invite,
    pub default_invite: Option<DefaultInvite>,
    pub server_banner_url: Option<String>,
    pub trend: Trend,
    pub joins: Vec<Join>,
    pub retention: Option<Retention>,
    pub quality: Option<Quality>,
    pub timing: Option<Timing>,
    pub ranking: Option<Ranking>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DefaultInvite {
    pub is_this: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Trend {
    /// `2026-12-21`, one a day.
    pub labels: Vec<String>,
    pub counts: Vec<f64>,
    pub departures: Vec<f64>,
    pub previous_arrivals: Vec<f64>,
    pub previous_departures: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Join {
    pub user_id: String,
    pub user_tag: String,
    pub avatar_url: Option<String>,
    pub joined_at: Option<DateTime<Utc>>,
    pub left_at: Option<DateTime<Utc>>,
    pub message_count: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Retention {
    pub total: i64,
    pub stayed: i64,
    pub left: i64,
    pub retention_pct: Option<f64>,
    pub survival: HashMap<String, Survival>,
    pub avg_lifetime_days: Option<f64>,
    pub median_lifetime_days: Option<f64>,
    pub same_day_leavers: i64,
    pub same_day_leavers_pct: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Survival {
    pub rate: Option<f64>,
    pub eligible: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Quality {
    pub analyzed: i64,
    pub sampled: bool,
    pub avg_messages: Option<f64>,
    pub guild_avg_messages: Option<f64>,
    pub avg_level: Option<f64>,
    pub guild_avg_level: Option<f64>,
    pub ghost: HashMap<String, i64>,
    pub bots: i64,
    pub young_accounts: i64,
    pub young_accounts_pct: Option<f64>,
    pub sanctioned_members: i64,
    pub sanctions_count: i64,
    pub top_sanctioned: Vec<Sanctioned>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Sanctioned {
    pub user_id: String,
    pub user_tag: String,
    pub count: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Timing {
    pub hourly: Vec<f64>,
    pub weekday: Vec<f64>,
    pub cumulative: Vec<f64>,
    pub labels: Vec<String>,
    pub peak_hour: Option<u32>,
    pub peak_weekday: Option<usize>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Ranking {
    pub rank: Option<i64>,
    pub total_codes: i64,
    pub share_pct: Option<f64>,
    pub top_codes: Vec<TopCode>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct TopCode {
    pub code: String,
    pub joins: i64,
}
