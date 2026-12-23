//! What the bot answers about the drops, and what the page reads of the
//! economy for the drops of items.
use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

use super::rules::{self, ACTIVITY_OFF};

/// `/drops`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    #[serde(flatten)]
    pub global: Global,
    pub configs: Vec<Kind>,
    /// By kind, over the last seven days.
    #[serde(default)]
    pub weekly_outcomes: HashMap<String, Outcomes>,
    /// Claims the bot gave up paying, over the same days.
    #[serde(default)]
    pub abandoned_claims: i64,
    /// The texts of the announcement in the language of the server, with their
    /// holes: the script of the page fills them.
    pub announcement: Option<Json>,
    #[serde(default)]
    pub recent_drops: Vec<Fallen>,
    #[serde(default)]
    pub recent_drops_has_more: bool,
}

/// The settings all the kinds share.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Global {
    /// The module's own switch: the page never sends it.
    pub drops_enabled: bool,
    pub drop_channel_id: Option<String>,
    pub drop_mention_role_id: Option<String>,
    pub drop_mention_jackpot_only: bool,
    pub drop_lifetime_minutes: i64,
    #[serde(default)]
    pub drop_delete_after_minutes: i64,
    pub drop_jackpot_enabled: bool,
    pub drop_jackpot_chance: i64,
    pub drop_jackpot_multiplier: i64,
    #[serde(default)]
    pub drop_claim_rules: ClaimRules,
}

/// Who may claim; zero and `None` ask for nothing.
#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClaimRules {
    pub daily_limit: i64,
    pub min_member_days: i64,
    pub required_role_id: Option<String>,
}

/// The settings of one kind of drop.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kind {
    #[serde(rename = "type")]
    pub kind: String,
    pub next_drop_at: Option<DateTime<Utc>>,
    pub enabled: bool,
    /// What may fall, for the items.
    #[serde(default)]
    pub items: Vec<Chance>,
    pub channel_id: Option<String>,
    pub interval_minutes: i64,
    pub activity: Activity,
    pub first: Mode,
    pub race: Mode,
    pub window: Mode,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chance {
    pub item_id: String,
    pub weight: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub min_messages: i64,
    pub window_minutes: i64,
}

/// A way to claim. The race alone has `winner_count`, the window
/// `duration_minutes`.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mode {
    pub enabled: bool,
    pub min_amount: i64,
    pub max_amount: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub winner_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_minutes: Option<i64>,
}

impl Kind {
    /// What the bot starts a kind with, for one its answer lacks.
    pub fn usual(kind: &str) -> Self {
        let amounts = rules::usual_amounts(kind);
        let mode = |enabled, parts| Mode {
            enabled,
            min_amount: rules::part_of(amounts.min, parts),
            max_amount: rules::part_of(amounts.max, parts),
            winner_count: None,
            duration_minutes: None,
        };
        Self {
            kind: kind.to_owned(),
            next_drop_at: None,
            enabled: false,
            items: Vec::new(),
            channel_id: None,
            interval_minutes: rules::USUAL_INTERVAL,
            activity: Activity {
                min_messages: ACTIVITY_OFF,
                window_minutes: rules::USUAL_ACTIVITY_WINDOW,
            },
            first: mode(true, 1),
            race: Mode {
                winner_count: Some(rules::USUAL_RACE_WINNERS),
                ..mode(false, 2)
            },
            window: Mode {
                duration_minutes: Some(rules::USUAL_WINDOW),
                ..mode(false, 4)
            },
        }
    }
}

/// The closed drops of a kind, and those nobody claimed.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
pub struct Outcomes {
    pub closed: i64,
    pub unclaimed: i64,
}

/// `/drops/history`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryAnswer {
    pub drops: Vec<Fallen>,
    pub has_more: bool,
}

/// A drop that fell in a channel.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fallen {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// `None` for all kinds but the items, and for an item since removed.
    pub item: Option<FallenItem>,
    pub mode: String,
    /// Already multiplied when it is a jackpot.
    pub amount: i64,
    pub jackpot: bool,
    /// Zero for as many as come.
    pub max_claims: i64,
    pub claim_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct FallenItem {
    pub name: String,
    pub emoji: String,
}

/// `/drops/history/{id}`.
#[derive(Deserialize)]
pub struct WinnersAnswer {
    pub winners: Vec<Winner>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Winner {
    pub user_id: String,
    /// `None` once the member left the server.
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    /// `paid`, `pending` or `abandoned`.
    pub status: String,
}

/// `/economy/items`.
#[derive(Deserialize)]
pub struct Catalogue {
    pub items: Vec<GameItem>,
}

#[derive(Deserialize)]
pub struct GameItem {
    pub id: String,
    pub name: String,
    pub emoji: String,
    pub rarity: Option<String>,
}

/// `/economy/config`.
#[derive(Deserialize)]
pub struct Economy {
    pub config: EconomySettings,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EconomySettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub rpg_enabled: bool,
}
