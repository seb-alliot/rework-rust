//! What the bot answers about the reputation.
use runique::prelude::*;

use pages_core::dashboard::shared::people::role_tiers::Tier;

/// `/reputation`. An older bot sends less: what it lacks is left as usual.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub config: Config,
    pub leaderboard: Leaderboard,
    pub stats: Stats,
    /// The words of the announcement of a tier, in the server's language.
    #[serde(default)]
    pub announcement: Option<Announcement>,
    /// The roles of the tiers that the bot can't give.
    #[serde(default)]
    pub unmanageable_tier_role_ids: Vec<String>,
}

/// As `DEFAULT_REPUTATION_CONFIG` of the Svelte dashboard.
#[derive(Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
pub struct Config {
    pub daily_limit: i64,
    pub reaction_enabled: bool,
    pub reaction_emojis: Vec<String>,
    pub xp_per_rep: i64,
    pub coins_per_rep: i64,
    pub announce_channel_id: Option<String>,
    pub min_account_age_days: i64,
    pub min_member_days: i64,
    pub same_member_cooldown_days: i64,
    pub excluded_role_ids: Vec<String>,
    pub excluded_channel_ids: Vec<String>,
    pub tiers: Vec<Tier>,
}

/// The day after, which is how it goes without any setting.
pub const USUAL_COOLDOWN: i64 = 1;

impl Default for Config {
    fn default() -> Self {
        Self {
            daily_limit: 3,
            reaction_enabled: false,
            reaction_emojis: Vec::new(),
            xp_per_rep: 0,
            coins_per_rep: 0,
            announce_channel_id: None,
            min_account_age_days: 0,
            min_member_days: 0,
            same_member_cooldown_days: USUAL_COOLDOWN,
            excluded_role_ids: Vec::new(),
            excluded_channel_ids: Vec::new(),
            tiers: Vec::new(),
        }
    }
}

impl Config {
    /// How many limits are set on who thanks whom, and where.
    pub fn guards(&self) -> usize {
        [
            self.min_account_age_days > 0,
            self.min_member_days > 0,
            self.same_member_cooldown_days > USUAL_COOLDOWN,
            !self.excluded_role_ids.is_empty(),
            !self.excluded_channel_ids.is_empty(),
        ]
        .into_iter()
        .filter(|is_set| *is_set)
        .count()
    }
}

#[derive(Deserialize)]
pub struct Leaderboard {
    pub entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub user_id: String,
    pub total_rep: i64,
    pub rank: i64,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub total_votes: i64,
    #[serde(rename = "votesLast7Days")]
    pub votes_this_week: i64,
    #[serde(rename = "activeGivers7Days")]
    pub givers_this_week: i64,
    pub last_vote_at: Option<DateTime<Utc>>,
}

/// Read by `tier_preview.js`, which fills `{user}`, `{role}` and `{threshold}`.
#[derive(Deserialize, Serialize)]
pub struct Announcement {
    pub locale: String,
    pub title: String,
    pub body: String,
}

/// `/reputation/votes`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub votes: Vec<Vote>,
    pub next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vote {
    pub id: String,
    /// `ADJUSTMENT` for the points the staff gives or takes.
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub value: Option<i64>,
    pub giver_id: String,
    pub giver_name: Option<String>,
    pub giver_avatar_url: Option<String>,
    pub receiver_id: String,
    pub receiver_name: Option<String>,
    pub receiver_avatar_url: Option<String>,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub message_url: Option<String>,
}
