//! What the page of the raids answers, as sent in JSON.
use std::borrow::Cow;

use runique::prelude::{Serialize, serde_json::Value};

use crate::{WithRow, formulaires::adventure::raid_spells::RaidSpell};
use base_writing::format::iso_date;
use entities_games::{rpg_raid as raid, rpg_raid_team as team};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishedRaid<'a> {
    pub id: &'a str,
    pub boss_name: &'a str,
    pub boss_emoji: &'a str,
    pub boss_level: i32,
    pub opens_at: String,
    pub resolved_at: Option<String>,
    pub teams: Vec<FinishedTeam<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishedTeam<'a> {
    pub team_name: &'a str,
    pub total_health: i32,
    pub remaining_health: i32,
    pub defeated: bool,
}

/// A finished raid, with what its teams left of the boss.
pub(super) fn finished<'a>(raid: &'a raid::Model, teams: &'a [team::Model]) -> FinishedRaid<'a> {
    let teams = teams
        .iter()
        .filter(|team| team.raid_id == raid.id)
        .map(|team| FinishedTeam {
            team_name: &team.team_name,
            total_health: team.total_health,
            remaining_health: team.remaining_health,
            defeated: team.defeated_at.is_some(),
        });
    FinishedRaid {
        id: &raid.id,
        boss_name: &raid.boss_name,
        boss_emoji: &raid.boss_emoji,
        boss_level: raid.boss_level,
        opens_at: iso_date(&raid.opens_at),
        resolved_at: raid.resolved_at.as_ref().map(iso_date),
        teams: teams.collect(),
    }
}

#[derive(Serialize)]
pub struct RaidAnswer<'a> {
    pub bosses: Vec<Value>,
    pub(crate) spells: &'static [RaidSpell<&'static str>],
    pub state: RaidState<'a>,
    pub recap: Option<RaidRecap<'a>>,
    pub history: Vec<FinishedRaid<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidState<'a> {
    pub enabled: bool,
    pub team_mode: &'a str,
    pub next_opens_at: Option<String>,
    pub open: Option<Value>,
    pub teams: Vec<WithRow<TeamCounts>>,
}

/// How the last raid went.
#[derive(Serialize)]
pub struct RaidRecap<'a> {
    pub raid: Value,
    pub teams: Vec<WithRow<TeamCounts>>,
    pub strikers: Vec<RaidContribution<'a>>,
}

#[derive(Serialize)]
pub struct TeamCounts {
    #[serde(rename = "_count")]
    pub count: AssaultCount,
}

#[derive(Serialize)]
pub struct AssaultCount {
    pub assaults: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidContribution<'a> {
    pub user_id: &'a str,
    pub damage: i64,
    pub assaults: i64,
    pub display_name: Cow<'a, str>,
}
