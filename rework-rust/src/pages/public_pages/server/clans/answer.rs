//! What the bot answers of the clans of a server, of what a visitor looks for
//! in them, and of its RPG. The parts whose module is off are left out.
use runique::{axum::http::request::Parts, prelude::*};

use super::Asked;
use crate::{
    bot::relay::read_from_bot,
    pages::{
        dashboard::shared::{page_links::query_of, translated_texts::text_with},
        public_pages::server::Face,
    },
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Debts {
    pub total: f64,
    pub total_engaged: f64,
    pub debtor_count: i64,
    pub clans: Vec<ClanDebts>,
    #[serde(default)]
    pub unaffiliated: Vec<Debtor>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanDebts {
    pub id: String,
    pub name: String,
    pub role_color: Option<String>,
    pub total_debt: f64,
    pub total_engaged: f64,
    pub debtor_count: i64,
    pub debtors: Vec<Debtor>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Debtor {
    #[serde(flatten)]
    pub person: Person,
    pub amount: f64,
    /// The part staked in bets that aren't settled: it goes if the bet falls.
    pub engaged: f64,
    pub clan_id: Option<String>,
    pub clan_name: Option<String>,
    pub clan_color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bet {
    pub subject: String,
    #[serde(default)]
    pub credit_used: f64,
    pub winning_side_label: Option<String>,
    #[serde(default)]
    pub winners: Vec<Side>,
    #[serde(default)]
    pub losers: Vec<Side>,
    pub resolved_at: DateTime<Utc>,
}

/// Someone who took part in a bet.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    pub display_name: String,
    pub clan_name: Option<String>,
    /// What was won above the stake, never the whole pot.
    pub net_gain: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bettor {
    #[serde(flatten)]
    pub person: Person,
    pub wins: i64,
    pub losses: i64,
    pub net_gain: f64,
    pub best_streak: i64,
    pub podium_rank: Option<i64>,
    #[serde(default)]
    pub reward: f64,
}

/// What the podium earns at the end of the season.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BettorRewards {
    pub top1: f64,
    pub top2: f64,
    pub top3: f64,
    pub role_name: Option<String>,
    pub role_color: Option<String>,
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

/// `/api/public/guilds/{guild_id}/rpg`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rpg {
    pub enabled: bool,
    pub clans_enabled: bool,
    pub guild_name: Option<String>,
    pub guild_icon: Option<String>,
    pub clans: Vec<RpgClan>,
    pub quests: Vec<Quest>,
    pub raid: Option<Raid>,
    pub raid_recap: Option<RaidRecap>,
    pub solo: Option<Solo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpgClan {
    pub id: String,
    pub name: String,
    pub role_color: Option<String>,
    pub member_count: i64,
    pub raid: Option<ClanRaid>,
    #[serde(default)]
    pub quests: Vec<Progress>,
}

/// The health left to the boss a clan fights.
#[derive(Deserialize)]
pub struct ClanRaid {
    pub remaining: f64,
    pub total: f64,
    pub defeated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub quest_id: String,
    pub current: f64,
    pub target: f64,
    pub completed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quest {
    pub id: String,
    pub name: String,
    pub description: String,
    pub objective: String,
    pub target: f64,
    pub window_hours: f64,
    pub window_ends_at: DateTime<Utc>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RaidStatus {
    Open,
    Scheduled,
    #[serde(other)]
    Over,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Raid {
    pub status: RaidStatus,
    pub team_mode: String,
    pub boss_name: String,
    pub boss_level: i64,
    pub opens_at: DateTime<Utc>,
    pub closes_at: DateTime<Utc>,
}

impl Raid {
    /// Each clan has its own boss. Otherwise the raid is fought by RPG guilds, and
    /// says nothing of the clans.
    pub fn opposes_clans(&self) -> bool {
        self.status == RaidStatus::Open && self.team_mode == "CLAN"
    }
}

/// The last raid, told for a day.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidRecap {
    pub boss_name: String,
    pub boss_emoji: Option<String>,
    pub boss_level: i64,
    pub resolved_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub teams: Vec<Team>,
    #[serde(default)]
    pub strikers: Vec<Striker>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub team_name: String,
    pub remaining_health: f64,
    pub defeated: bool,
}

#[derive(Deserialize)]
pub struct Striker {
    #[serde(flatten)]
    pub person: Person,
    pub damage: f64,
    pub assaults: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Solo {
    pub leaderboard: Vec<Player>,
    pub quests: Vec<Quest>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    #[serde(flatten)]
    pub person: Person,
    pub rank: i64,
    pub level: i64,
    pub monsters_killed: i64,
    pub bosses_killed: i64,
    pub tower_floor: Option<i64>,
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
pub async fn found(request: &Parts, guild_id: &str, asked: &Asked) -> Option<Found> {
    let words = asked.words()?;
    let query = query_of(&[("q", words)]);
    let address = format!("/api/public/guilds/{guild_id}/clans/search{query}");
    Some(read_from_bot(request, &address).await.unwrap_or_default())
}
