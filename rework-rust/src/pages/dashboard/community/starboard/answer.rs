//! What the bot answers about the starboard.
use std::collections::BTreeMap;

use runique::prelude::*;

use pages_core::dashboard::shared::people::role_tiers::Tier;

/// `/starboard`. An older bot sends less: what it lacks is left as usual.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub config: Config,
    pub stats: Stats,
    #[serde(default)]
    pub top_entries: Vec<Entry>,
    #[serde(default)]
    pub channel_stats: Vec<ChannelStats>,
    #[serde(default)]
    pub health: Health,
    /// The words of the message, in the server's language.
    #[serde(default)]
    pub message_labels: Option<Labels>,
    #[serde(default)]
    pub blocked_members: Vec<Blocked>,
    #[serde(default)]
    pub top_authors: Vec<Author>,
    /// The roles of the tiers that the bot can't give.
    #[serde(default)]
    pub unmanageable_tier_role_ids: Vec<String>,
}

/// As `defaultStarboardSettings` of the bot.
#[derive(Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
pub struct Config {
    pub channel_id: Option<String>,
    pub threshold: i64,
    pub upvote_emojis: Vec<String>,
    pub downvote_emojis: Vec<String>,
    pub count_embed_reactions: bool,
    pub auto_react_embed: bool,
    pub ignore_author_votes: bool,
    pub remove_below_threshold: bool,
    pub allow_bots: bool,
    pub notify_author: bool,
    pub embed_color: String,
    pub max_message_age_days: i64,
    /// In the order of the ids: the version of the page depends on it.
    pub channel_thresholds: BTreeMap<String, i64>,
    pub blocked_user_ids: Vec<String>,
    pub reward_xp: i64,
    pub reward_coins: i64,
    pub tiers: Vec<Tier>,
    pub watched_channels: Vec<String>,
    pub ignored_channels: Vec<String>,
    pub auto_react_channels: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            channel_id: None,
            threshold: 5,
            upvote_emojis: vec!["👍".to_string()],
            downvote_emojis: vec!["👎".to_string()],
            count_embed_reactions: true,
            auto_react_embed: true,
            ignore_author_votes: true,
            remove_below_threshold: true,
            allow_bots: false,
            notify_author: false,
            embed_color: "#F5C518".to_string(),
            max_message_age_days: 0,
            channel_thresholds: BTreeMap::new(),
            blocked_user_ids: Vec::new(),
            reward_xp: 0,
            reward_coins: 0,
            tiers: Vec::new(),
            watched_channels: Vec::new(),
            ignored_channels: Vec::new(),
            auto_react_channels: Vec::new(),
        }
    }
}

impl Config {
    /// How many limits are set on what gets there.
    pub fn guards(&self) -> usize {
        [
            self.max_message_age_days > 0,
            !self.channel_thresholds.is_empty(),
            !self.blocked_user_ids.is_empty(),
        ]
        .into_iter()
        .filter(|is_set| *is_set)
        .count()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub posted_recent: i64,
    pub avg_peak_recent: Option<f64>,
    pub best_peak_recent: Option<f64>,
    pub on_board: i64,
    pub last_posted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelStats {
    pub channel_id: String,
    pub count: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Health {
    /// `None` when the bot can't tell.
    pub channel_found: Option<bool>,
    /// As Discord names them.
    pub missing_permissions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Labels {
    pub jump_button: String,
    /// `{up}` and `{down}` are filled in the browser.
    pub footer_votes: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Blocked {
    pub user_id: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Author {
    pub author_id: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub count: i64,
    pub best_score: i64,
}

/// `/starboard/entries`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub entries: Vec<Entry>,
    pub next_cursor: Option<String>,
}

/// A message that got there once.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub author_id: String,
    pub author_name: Option<String>,
    pub avatar_url: Option<String>,
    pub channel_id: String,
    pub created_at: DateTime<Utc>,
    pub excerpt: Option<String>,
    pub image_url: Option<String>,
    /// Taken away by the staff.
    #[serde(default)]
    pub blocked: bool,
    pub on_board: bool,
    pub score: i64,
    pub peak_score: i64,
    pub upvotes: i64,
    pub downvotes: i64,
    pub message_url: String,
    pub star_url: Option<String>,
}
