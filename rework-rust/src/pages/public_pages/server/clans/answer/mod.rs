//! What the bot answers of the clans of a server, of what a visitor looks for
//! in them, and of its RPG. The parts whose module is off are left out.
mod bets_and_debts;
mod rpg_answer;

use runique::{axum::http::request::Parts, prelude::*};

use super::Asked;
use crate::server::Face;
use base::bot::relay::read_from_bot;
use pages_core::dashboard::shared::{
    page::page_links::query_of, writing::translated_texts::text_with,
};

pub use bets_and_debts::{Bet, Bettor, BettorRewards, ClanDebts, Debtor, Debts, Side};
pub use rpg_answer::{
    ClanRaid, Player, Progress, Quest, Raid, RaidRecap, RaidStatus, Rpg, RpgClan,
};

/// `/api/public/guilds/{guild_id}/clans`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Clans {
    pub enabled: bool,
    pub guild_name: Option<String>,
    pub guild_icon: Option<String>,
    pub current_clan_season: Option<i64>,
    pub clan_season_starts_at: Option<DateTime<Utc>>,
    pub clan_season_ends_at: Option<DateTime<Utc>>,
    pub clans: Vec<Clan>,
    pub recent_scores: Vec<Score>,
    pub debts_enabled: bool,
    pub debts: Option<Debts>,
    pub bets_enabled: bool,
    pub recent_bets: Vec<Bet>,
    pub bettors: Vec<Bettor>,
    pub bettor_rewards: Option<BettorRewards>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clan {
    pub id: String,
    pub name: String,
    pub role_color: Option<String>,
    pub total_xp: f64,
    pub member_count: i64,
    #[serde(default)]
    pub top_participants: Vec<Participant>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    #[serde(default)]
    pub user_id: Option<String>,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

impl Person {
    pub fn face(&self) -> Face {
        let id = self.user_id.as_deref().unwrap_or(&self.display_name);
        Face::of(id, &self.display_name, self.avatar_url.as_deref())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Participant {
    #[serde(flatten)]
    pub person: Person,
    /// Found by the search only.
    pub clan_id: Option<String>,
    /// `None`: found by the search, without a point this season.
    pub rank: Option<i64>,
    pub xp: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    pub id: String,
    pub amount: f64,
    /// What was staked without having it: it moved no score.
    #[serde(default)]
    pub credit: f64,
    pub source: String,
    pub is_clan: bool,
    #[serde(flatten)]
    pub person: Person,
    pub clan_name: Option<String>,
    pub clan_color: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// `/api/public/guilds/{guild_id}/clans/search`: beyond the first ones the page
/// has, with their true rank.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Found {
    pub participants: Vec<Participant>,
    pub scores: Vec<Score>,
    /// How many match in each clan.
    pub match_counts: HashMap<String, i64>,
    pub bets: Vec<Bet>,
    pub bettors: Vec<Bettor>,
    pub debts: Vec<Debtor>,
}

impl Clans {
    /// What the members owe, on a server that shows it.
    pub fn open_debts(&self) -> Option<&Debts> {
        self.debts.as_ref().filter(|_| self.debts_enabled)
    }

    /// `Guerre des clans - saison 3`.
    pub fn season_name(&self) -> String {
        let season = self.current_clan_season.unwrap_or(1).to_string();
        text_with("clan_public_header_subtitle", &[("n", &season)])
    }
}

pub async fn clans(request: &Parts, guild_id: &str) -> Result<Clans, StatusCode> {
    read_from_bot(request, &format!("/api/public/guilds/{guild_id}/clans")).await
}

pub async fn rpg(request: &Parts, guild_id: &str) -> Result<Rpg, StatusCode> {
    read_from_bot(request, &format!("/api/public/guilds/{guild_id}/rpg")).await
}

/// What the visitor looks for; `None` when they look for nothing. A search that
/// fails finds nothing.
pub async fn find_clan_or_member(request: &Parts, guild_id: &str, asked: &Asked) -> Option<Found> {
    let words = asked.words()?;
    let query = query_of(&[("q", words)]);
    let address = format!("/api/public/guilds/{guild_id}/clans/search{query}");
    Some(read_from_bot(request, &address).await.unwrap_or_default())
}
