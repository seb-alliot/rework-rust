//! What the bot answers about the ranking.
use runique::prelude::*;

use super::{Row, avatar, days, named};
use crate::{answer::Tier, safe_color};
use pages_core::dashboard::shared::writing::translated_texts::{number, text_with};

/// `/ranked/leaderboard`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ranking {
    pub(super) rows: Vec<Ranked>,
    pub(super) total: i64,
    pub(super) page: i64,
    pub(super) page_count: i64,
    #[serde(default)]
    pub(super) search_limited: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ranked {
    pub(super) rank: i64,
    pub(super) user_id: String,
    pub(super) rp: i64,
    pub(super) tier: Tier,
    #[serde(default)]
    pub(super) streak_days: i64,
    #[serde(default)]
    pub(super) flames: usize,
    /// On how many servers, in the global ranking.
    #[serde(default)]
    guilds: i64,
    pub(super) display_name: Option<String>,
    pub(super) avatar_url: Option<String>,
}

/// `/ranked/global`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct Global {
    pub(super) leaderboard: Vec<Ranked>,
}

/// `/ranked/members/{id}`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct File {
    pub(super) profile: Profile,
    #[serde(default)]
    pub(super) history: Vec<Move>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Profile {
    pub(super) display_name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) rank: i64,
    pub(super) total_ranked: i64,
    pub(super) rp: i64,
    pub(super) peak_rp: i64,
    pub(super) rp_remaining: i64,
    pub(super) tier: Tier,
    pub(super) next_tier: Option<Tier>,
    pub(super) streak_days: i64,
    pub(super) streak_alive: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Move {
    pub(super) delta: i64,
    pub(super) rp_after: i64,
    pub(super) source: String,
    pub(super) created_at: DateTime<Utc>,
}

impl Ranked {
    pub(super) fn shown(self, opens: String, opened: Option<&str>) -> Row {
        Row {
            rank: self.rank,
            medal: "",
            is_open: opened == Some(self.user_id.as_str()),
            name: named(self.display_name, &self.user_id),
            avatar_url: avatar(self.avatar_url),
            flames: "🔥".repeat(self.flames),
            streak: days(self.streak_days),
            tier: self.tier.name,
            color: safe_color(&self.tier.color).to_string(),
            rp: number(self.rp),
            servers: text_with("prg_global_guilds", &[("count", &self.guilds.to_string())]),
            opens,
        }
    }
}
