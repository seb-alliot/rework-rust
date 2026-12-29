//! What is told of the clans of a server, of what a visitor looks for in them,
//! and of its RPG. The parts whose module is off are left out.
mod bets_and_debts;
mod rpg_answer;

use runique::prelude::{serde_json, *};
use serde::de::DeserializeOwned;

use super::Asked;
use crate::server::Face;
use base_web::response::Failure;
use guild_clans::public_page;
use guild_economy::public_page as rpg_page;
use tools::writing::translated_texts::text_with;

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

/// What the rule wrote, as this page reads it.
fn read<T: DeserializeOwned>(written: Result<String, Failure>) -> Result<T, StatusCode> {
    let written = written.map_err(|failure| failure.into_response().status())?;
    serde_json::from_str(&written).map_err(|error| {
        tracing::error!(%error, "page publique des clans illisible");
        StatusCode::INTERNAL_SERVER_ERROR
    })
}

pub async fn clans(engine: &AEngine, guild_id: &str) -> Result<Clans, StatusCode> {
    read(Box::pin(public_page::board(engine, guild_id)).await)
}

pub async fn rpg(engine: &AEngine, guild_id: &str) -> Result<Rpg, StatusCode> {
    read(Box::pin(rpg_page::game(engine, guild_id)).await)
}

/// What the visitor looks for; `None` when they look for nothing. A search that
/// fails finds nothing.
pub async fn find_clan_or_member(engine: &AEngine, guild_id: &str, asked: &Asked) -> Option<Found> {
    let words = asked.words()?;
    let found = Box::pin(public_page::find(engine, guild_id, words)).await;
    Some(read(found).unwrap_or_default())
}
