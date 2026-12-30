//! The pictures of the statistics, which only the TypeScript bot draws.
use runique::prelude::{Duration, Serialize};

/// A picture may wait for those of the members, of the server and of its emojis.
const LONGEST_DRAWING: Duration = Duration::from_secs(30);

/// What `/serverstats` shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStats<'a> {
    /// Whether Kotbo's name is on the picture depends on the server.
    pub guild_id: &'a str,
    pub guild_name: &'a str,
    pub icon_url: Option<String>,
    pub period_days: i64,
    pub stats: ServerFigures,
    /// The oldest day first.
    pub daily_messages: Vec<i32>,
    pub tops: ServerTops,
    /// `fr` or `en`.
    pub locale: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerFigures {
    pub total_messages: i64,
    /// In minutes.
    pub total_voice: i64,
    pub new_members: i64,
    pub active_members: i64,
    pub total_members: i64,
}

/// Three lines at the most in each.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerTops {
    pub message_members: Vec<Line>,
    pub message_channels: Vec<Line>,
    pub voice_members: Vec<Line>,
    pub voice_channels: Vec<Line>,
    pub emojis: Vec<Line>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub label: String,
    /// As it is shown.
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    /// From 0 to 1, against the first line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f64>,
}

/// What `/stats` shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberStats<'a> {
    pub guild_id: &'a str,
    pub username: &'a str,
    pub period_days: i64,
    pub stats: MemberFigures,
    /// The oldest first.
    pub daily: Vec<MemberDay>,
    /// `fr` or `en`.
    pub locale: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberFigures {
    pub total_messages: i64,
    /// In minutes.
    pub total_voice: i64,
    pub active_days: usize,
    pub peak_day_messages: i32,
}

#[derive(Serialize)]
pub struct MemberDay {
    /// `2026-12-30`.
    pub date: String,
    pub messages: i32,
    pub voice: i32,
}

/// As a PNG.
pub async fn server_stats_picture(asked: &ServerStats<'_>) -> Result<Vec<u8>, String> {
    drawn("analytics/server-stats-image", asked).await
}

/// As a PNG.
pub async fn member_stats_picture(asked: &MemberStats<'_>) -> Result<Vec<u8>, String> {
    drawn("analytics/member-stats-image", asked).await
}

async fn drawn(path: &str, asked: &impl Serialize) -> Result<Vec<u8>, String> {
    let drawn = super::send_to_bot_and_wait(path, asked, LONGEST_DRAWING).await?;
    let drawn = drawn.bytes().await.map_err(|error| error.to_string())?;
    Ok(drawn.to_vec())
}
