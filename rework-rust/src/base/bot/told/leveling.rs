//! The pictures of the levels, which only the TypeScript bot draws.
use runique::prelude::{Duration, Serialize};

/// A picture may wait for those of the members.
const LONGEST_DRAWING: Duration = Duration::from_secs(30);

/// What `/rank` shows. The bot adds what the member chose for their card, and reads their
/// achievements again.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankCard<'a> {
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub level: i64,
    pub xp: i64,
    pub rank: u64,
    /// `fr` or `en`.
    pub locale: &'a str,
}

/// What `/leaderboard` shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaderboard<'a> {
    /// Whether Kotbo's name is on the picture depends on the server.
    pub guild_id: &'a str,
    /// The first one first, ten at the most.
    pub members: Vec<DrawnMember>,
    /// `messages`, `voice`, `mixed` or `xp`.
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub period_days: i64,
    pub curve: DrawnCurve,
    /// `fr` or `en`.
    pub locale: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawnMember {
    pub name: String,
    pub score: i64,
    pub avatar_url: Option<String>,
    pub level: i64,
}

/// How much XP each level asks.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawnCurve {
    pub base_xp: f64,
    pub linear_xp: f64,
    pub exponent: f64,
    /// 0 for no ceiling.
    pub max_level: i64,
}

/// What `/profile` shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCard<'a> {
    /// Whether Kotbo's name is on the picture depends on the server.
    pub guild_id: &'a str,
    pub display_name: &'a str,
    pub username: &'a str,
    pub avatar_url: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bio: Option<&'a str>,
    pub message_count: i32,
    /// As it is shown.
    pub voice_time: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standing: Option<DrawnStanding>,
    /// As it is shown.
    pub joined_at: String,
    /// Their names.
    pub roles: Vec<&'a str>,
    /// Since when they boost the server, as it is shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub booster: Option<String>,
    pub curve: DrawnCurve,
    /// `fr` or `en`.
    pub locale: &'a str,
}

#[derive(Serialize)]
pub struct DrawnStanding {
    pub level: i64,
    pub xp: i64,
    pub rank: u64,
}

/// As a PNG.
pub async fn profile_card_picture(asked: &ProfileCard<'_>) -> Result<Vec<u8>, String> {
    drawn("leveling/profile-card", asked).await
}

/// As a PNG.
pub async fn rank_card_picture(asked: &RankCard<'_>) -> Result<Vec<u8>, String> {
    drawn("leveling/rank-card", asked).await
}

/// As a PNG.
pub async fn leaderboard_picture(asked: &Leaderboard<'_>) -> Result<Vec<u8>, String> {
    drawn("leveling/leaderboard-image", asked).await
}

async fn drawn(path: &str, asked: &impl Serialize) -> Result<Vec<u8>, String> {
    let drawn = super::send_to_bot_and_wait(path, asked, LONGEST_DRAWING).await?;
    let drawn = drawn.bytes().await.map_err(|error| error.to_string())?;
    Ok(drawn.to_vec())
}
