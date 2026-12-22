//! What the bot answers to the views of Analytics, as far as they read it.
use runique::prelude::*;

/// A measure of the period and of the one before.
#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub struct Compared {
    pub value: f64,
    pub previous: f64,
}

/// `/analytics/activity`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    pub voice_available: bool,
    pub kpis: Kpis,
    pub series: Vec<Day>,
    pub top_channels: Vec<TopChannel>,
    pub anomalies: Vec<Anomaly>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Kpis {
    pub messages: Compared,
    pub active_members: Compared,
    pub voice_minutes: Compared,
    pub net_joins: Compared,
    pub member_count: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Day {
    pub date_key: String,
    pub messages: f64,
    pub voice_minutes: f64,
    pub prev_messages: f64,
    pub prev_voice_minutes: f64,
    pub active_members: f64,
    pub prev_active_members: f64,
    pub joined: f64,
    pub left: f64,
    pub prev_joined: f64,
    pub prev_left: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopChannel {
    pub name: Option<String>,
    #[serde(default)]
    pub messages: f64,
}

/// A day far from the same weekdays.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Anomaly {
    pub date_key: String,
    pub metric: String,
    pub value: f64,
    pub expected: f64,
    pub direction: String,
    pub driver: Option<Driver>,
}

/// The channel that made most of it.
#[derive(Deserialize)]
pub struct Driver {
    pub name: Option<String>,
    #[serde(default)]
    pub share: f64,
}

/// `/analytics/activity/hourly`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Hourly {
    pub available: bool,
    pub points: Vec<HourPoint>,
    pub prev: Vec<HourPoint>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct HourPoint {
    /// `2026-12-21 14`.
    pub key: String,
    pub messages: f64,
    pub voice_minutes: f64,
    pub active_members: f64,
}

/// `/analytics/activity/breakdown`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Breakdown {
    pub available: bool,
    pub dates: Vec<String>,
    pub groups: Vec<Group>,
    pub other: Vec<f64>,
}

#[derive(Deserialize)]
pub struct Group {
    pub id: Option<String>,
    pub name: Option<String>,
    #[serde(default)]
    pub values: Vec<f64>,
}

/// A note of the team on a day: `/analytics/annotations`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    pub id: String,
    pub date_key: String,
    pub label: String,
    #[serde(default)]
    pub author_id: String,
    pub author_name: Option<String>,
}

/// `/analytics/content`, as the overview reads it.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Content {
    pub totals: HashMap<String, f64>,
    pub previous: Option<HashMap<String, f64>>,
    pub emojis: Vec<Emoji>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Emoji {
    pub key: String,
    #[serde(default)]
    pub count: f64,
    pub name: Option<String>,
    pub image_url: Option<String>,
}

/// The old `/analytics`: what is on now, and the totals of the period.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Legacy {
    pub live: Option<Live>,
    pub totals: Option<Totals>,
    pub daily_trend: Vec<TrendDay>,
    pub role_distribution: Vec<RoleShare>,
    pub clan_tag: Option<String>,
    pub clan_tag_badge_url: Option<String>,
    pub clan_tagged_members_count: Option<f64>,
}

/// How many members hold a role.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RoleShare {
    pub role_id: String,
    pub role_name: String,
    pub color: Option<String>,
    pub count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Live {
    pub online_members: i64,
    pub idle_members: i64,
    pub dnd_members: i64,
    pub voice_connected: i64,
    pub humans_count: i64,
    pub bots_count: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Totals {
    pub active_days: i64,
    pub sanctions: i64,
    pub retention_rate: f64,
    pub avg_tenure_days: f64,
    pub inactive_members: i64,
    pub messages_trend: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct TrendDay {
    pub date_key: String,
    pub peak_online: f64,
    pub peak_voice: f64,
    pub voice_sessions: f64,
    pub tagged_members_count: f64,
}
