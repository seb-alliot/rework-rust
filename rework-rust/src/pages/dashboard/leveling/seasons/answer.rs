//! The seasons of the server, as the bot answers them.
use runique::chrono::TimeDelta;
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked,
    announcements::Labels,
    prizes::{Outcome, Prize, Rank, Tier},
    standings::{RankedStanding, XpStanding},
};
use dashboard_frame::people::assignable_roles::BotRights;
use tools::writing::translated_texts::{day, text, text_with};

/// `/seasons`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub seasons: Vec<Season>,
    pub active_season: Option<Season>,
    #[serde(default)]
    pub active_leaderboard: Vec<XpStanding>,
    pub active_totals: Option<Totals>,
    #[serde(default)]
    pub active_ranked_leaderboard: Vec<RankedStanding>,
    pub announcement: Option<Labels>,
    pub bot_role_access: Option<BotRights>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Upcoming,
    Active,
    Ended,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    pub id: String,
    pub number: i64,
    pub name: String,
    pub status: Status,
    pub start_date: DateTime<Utc>,
    pub end_date: DateTime<Utc>,
    pub rewards: Option<Vec<Prize<Rank>>>,
    pub tiers: Option<Vec<Prize<Tier>>>,
    pub top_role_id: Option<String>,
    pub announce_channel_id: Option<String>,
    #[serde(default)]
    pub auto_renew: bool,
    #[serde(default)]
    pub remind_before_end: bool,
    pub granted_rewards: Option<Vec<Outcome>>,
    pub stats: Option<Stats>,
    #[serde(rename = "_count")]
    pub count: Option<Count>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub participants: i64,
    pub total_xp: i64,
}

/// Written down when the season ended.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub participants: i64,
    pub total_xp: i64,
    pub top_xp: i64,
}

#[derive(Deserialize)]
pub struct Count {
    pub snapshots: i64,
}

impl Answer {
    pub fn next(&self) -> Option<&Season> {
        self.seasons
            .iter()
            .filter(|season| season.status == Status::Upcoming)
            .min_by_key(|season| season.start_date)
    }

    pub fn last_ended(&self) -> Option<&Season> {
        self.seasons
            .iter()
            .filter(|season| season.status == Status::Ended)
            .max_by_key(|season| season.end_date)
    }

    /// The season to change: an ended one doesn't any more.
    pub fn edited(&self, asked: &Asked) -> Option<&Season> {
        let id = asked.edit.as_deref()?;
        self.seasons
            .iter()
            .find(|season| season.id == id && season.status != Status::Ended)
    }

    pub fn board_of(&self, asked: &Asked) -> Option<&Season> {
        let id = asked.board.as_deref()?;
        self.seasons
            .iter()
            .find(|season| season.id == id && season.status == Status::Ended)
    }

    /// The ended season whose ranking the page needs.
    pub fn ranking_wanted(&self, asked: &Asked) -> Option<&str> {
        let shows_recap = self.active_season.is_none() && !asked.is_all();
        self.board_of(asked)
            .or_else(|| self.last_ended().filter(|_| shows_recap))
            .map(|season| season.id.as_str())
    }
}

impl Season {
    pub fn rewards(&self) -> &[Prize<Rank>] {
        self.rewards.as_deref().unwrap_or_default()
    }

    pub fn tiers(&self) -> &[Prize<Tier>] {
        self.tiers.as_deref().unwrap_or_default()
    }

    pub fn granted(&self) -> &[Outcome] {
        self.granted_rewards.as_deref().unwrap_or_default()
    }

    pub fn count_rewards(&self) -> usize {
        self.rewards().len() + self.tiers().len() + usize::from(self.top_role_id.is_some())
    }

    pub fn gives_coins(&self) -> bool {
        self.rewards().iter().any(|prize| prize.coins > 0)
            || self.tiers().iter().any(|prize| prize.coins > 0)
    }

    /// The roles it gives, once each.
    pub fn role_ids(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = Vec::new();
        let ranks = self.rewards().iter().map(|prize| &prize.role_id);
        let tiers = self.tiers().iter().map(|prize| &prize.role_id);
        for id in [&self.top_role_id].into_iter().chain(ranks).chain(tiers) {
            if let Some(id) = id.as_deref().filter(|id| !ids.contains(id)) {
                ids.push(id);
            }
        }
        ids
    }

    /// In percent of its length.
    pub fn progress(&self, now: DateTime<Utc>) -> i64 {
        let total = (self.end_date - self.start_date).num_seconds();
        if total <= 0 {
            return 100;
        }
        let elapsed = (now - self.start_date).num_seconds();
        (elapsed as f64 / total as f64 * 100.0)
            .clamp(0.0, 100.0)
            .round() as i64
    }

    /// A day begun counts.
    pub fn days_left(&self, now: DateTime<Utc>) -> i64 {
        let seconds = (self.end_date - now).num_seconds().max(0);
        (seconds as u64).div_ceil(TimeDelta::days(1).num_seconds() as u64) as i64
    }

    pub fn period(&self, zone: &Tz) -> String {
        text_with(
            "sea_period",
            &[
                ("start", &day(&self.start_date, zone)),
                ("end", &day(&self.end_date, zone)),
            ],
        )
    }

    pub fn start_question(&self) -> String {
        format!(
            "{}\n\n{}",
            text_with("sea_start_confirm_title", &[("name", &self.name)]),
            text("sea_start_confirm_desc"),
        )
    }

    pub fn delete_question(&self) -> String {
        format!(
            "{}\n\n{}",
            text_with("sea_delete_confirm_title", &[("name", &self.name)]),
            text("sea_delete_confirm_desc"),
        )
    }

    pub fn end_question(&self) -> String {
        let rewards = match self.count_rewards() {
            0 => text("sea_end_impact_no_rewards"),
            count => text_with("sea_end_impact_rewards", &[("count", &count.to_string())]),
        };
        let mut lines = vec![
            text_with("sea_end_confirm_title", &[("name", &self.name)]),
            String::new(),
            text("sea_end_confirm_desc"),
            format!("• {}", text("sea_end_impact_frozen")),
            format!("• {rewards}"),
            format!("• {}", text("sea_end_impact_xp_kept")),
        ];
        if self.auto_renew {
            lines.push(format!("• {}", text("sea_end_impact_renew")));
        }
        lines.join("\n")
    }
}
