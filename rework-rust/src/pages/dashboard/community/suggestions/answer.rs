//! What the bot answers about the suggestions.
use runique::prelude::*;

/// `/suggestions`. An older bot sends less: what it lacks is left as usual.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub config: Config,
    pub stats: Stats,
    /// Those left to decide.
    #[serde(default)]
    pub queue: Vec<Suggestion>,
    /// There are more of them than those sent.
    #[serde(default)]
    pub queue_truncated: bool,
    /// The words of the public message, in the server's language.
    #[serde(default)]
    pub message_labels: Option<Labels>,
    #[serde(default)]
    pub category_stats: Vec<CategoryStats>,
}

/// As `DEFAULT_SUGGESTION_CONFIG` of the Svelte dashboard.
#[derive(Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
pub struct Config {
    pub channel_id: Option<String>,
    pub require_comment: bool,
    pub vote_while_approved: bool,
    pub allowed_role_ids: Vec<String>,
    pub cooldown_minutes: i64,
    pub min_account_age_days: i64,
    pub min_member_days: i64,
    pub notify_author: bool,
    pub create_thread: bool,
    pub vote_threshold: Option<i64>,
    pub pin_at_threshold: bool,
    pub reward_xp: i64,
    pub reward_coins: i64,
    pub categories: Vec<String>,
    pub show_voters: bool,
    /// Not only the administrators.
    pub voters_for_moderators: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            channel_id: None,
            require_comment: true,
            vote_while_approved: false,
            allowed_role_ids: Vec::new(),
            cooldown_minutes: 0,
            min_account_age_days: 0,
            min_member_days: 0,
            notify_author: true,
            create_thread: false,
            vote_threshold: None,
            pin_at_threshold: false,
            reward_xp: 0,
            reward_coins: 0,
            categories: Vec::new(),
            show_voters: false,
            voters_for_moderators: false,
        }
    }
}

impl Config {
    /// How many limits are set on who suggests.
    pub fn guards(&self) -> usize {
        [
            self.cooldown_minutes,
            self.min_account_age_days,
            self.min_member_days,
        ]
        .into_iter()
        .filter(|limit| *limit > 0)
        .count()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub pending: i64,
    pub stale_pending: i64,
    pub created_recent: i64,
    /// Out of 1; `None` without a decision lately.
    pub acceptance_rate: Option<f64>,
    pub avg_response_hours: Option<f64>,
    pub last_created_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Pending,
    Approved,
    InProgress,
    Implemented,
    Rejected,
}

impl Status {
    pub const ALL: [Self; 5] = [
        Self::Pending,
        Self::Approved,
        Self::InProgress,
        Self::Implemented,
        Self::Rejected,
    ];

    /// As the bot writes it.
    pub fn code(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Approved => "APPROVED",
            Self::InProgress => "IN_PROGRESS",
            Self::Implemented => "IMPLEMENTED",
            Self::Rejected => "REJECTED",
        }
    }

    /// The name of its text.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "suggestions_status_pending",
            Self::Approved => "suggestions_status_approved",
            Self::InProgress => "suggestions_status_in_progress",
            Self::Implemented => "suggestions_status_implemented",
            Self::Rejected => "suggestions_status_rejected",
        }
    }

    /// As `components/data/badge.html` takes it.
    pub fn tone(self) -> &'static str {
        match self {
            Self::Pending => "warning",
            Self::Approved => "success",
            Self::InProgress => "neutral",
            Self::Implemented => "primary",
            Self::Rejected => "danger",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: String,
    pub user_id: String,
    #[serde(default)]
    pub username: String,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    pub content: String,
    pub status: Status,
    pub response_text: Option<String>,
    pub responded_by_name: Option<String>,
    pub upvotes: i64,
    pub downvotes: i64,
    pub created_at: DateTime<Utc>,
    pub message_url: Option<String>,
    #[serde(default)]
    pub thread_url: Option<String>,
    /// When it first had enough votes.
    #[serde(default)]
    pub threshold_reached_at: Option<DateTime<Utc>>,
    /// What its author was given.
    #[serde(default)]
    pub rewarded: Option<Rewarded>,
}

impl Suggestion {
    pub fn score(&self) -> i64 {
        self.upvotes - self.downvotes
    }

    pub fn author(&self) -> &str {
        if self.username.is_empty() {
            &self.user_id
        } else {
            &self.username
        }
    }
}

#[derive(Deserialize)]
pub struct Rewarded {
    pub xp: i64,
    pub coins: i64,
}

#[derive(Deserialize)]
pub struct CategoryStats {
    /// `None` for the suggestions with none.
    pub category: Option<String>,
    pub total: i64,
    pub pending: i64,
    pub accepted: i64,
}

/// Read by `message_preview.js` under the bot's own names.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Labels {
    status_field: String,
    votes_field: String,
    final_votes_field: String,
    /// `{up}` and `{down}` are filled in the browser.
    votes_value: String,
    response_field: String,
    pub vote_up: String,
    pub vote_down: String,
    status: HashMap<String, String>,
}

/// `/suggestions/list`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub suggestions: Vec<Suggestion>,
    pub next_cursor: Option<String>,
}
