//! The form of a quest.
use runique::prelude::*;

use super::{CLAN, GUILD, Quest, TEAM};
use crate::{Known, kept::kept};
use page_quests::objectives;
use tools::{
    discord::emojis::Emojis,
    forms::form_choices::SelectOption,
    writing::translated_texts::{text, text_with},
};

/// By theme, those the game has.
const OBJECTIVES: [(&str, &[&str]); 5] = [
    (
        "eco_quest_group_combat",
        &["MONSTER_KILLS", "BOSS_KILLS", "ADVENTURES_COMPLETED"],
    ),
    ("eco_quest_group_raid", &["RAID_ASSAULTS", "RAID_DAMAGE"]),
    (
        "eco_quest_group_tower",
        &["TOWER_FLOORS", "TOWER_MONSTER_KILLS", "TOWER_BOSS_KILLS"],
    ),
    (
        "eco_quest_group_gathering",
        &[
            "ITEMS_LOOTED",
            "FISH_CAUGHT",
            "ITEMS_CRAFTED",
            "UPGRADES_SUCCEEDED",
        ],
    ),
    (
        "eco_quest_group_economy",
        &[
            "SHOP_PURCHASES",
            "BLACK_MARKET_PURCHASES",
            "COINS_SPENT",
            "DAILY_CLAIMS",
        ],
    ),
];

#[derive(Serialize)]
pub(super) struct Form<'a> {
    title: String,
    saves: String,
    kept: String,
    pub(super) name: &'a str,
    pub(super) emoji: &'a str,
    pub(super) description: &'a str,
    scopes: [Scope; 2],
    is_team: bool,
    modes: [Mode; 2],
    is_by_guilds: bool,
    pub(super) objectives: Vec<Group>,
    pub(super) target: i64,
    hours: i64,
    xp: i64,
    coins: i64,
    coins_label: String,
    points: i64,
    are_clans_on: bool,
    are_guilds_on: bool,
    is_repeatable: bool,
    is_on: bool,
    emojis: Emojis,
}

#[derive(Serialize)]
struct Scope {
    id: &'static str,
    label: String,
    description: String,
    is_picked: bool,
}

#[derive(Serialize)]
struct Mode {
    option: SelectOption,
    is_off: bool,
}

#[derive(Serialize)]
pub(super) struct Group {
    label: String,
    pub(super) objectives: Vec<SelectOption>,
}

pub(super) fn mode_name(mode: &str) -> &'static str {
    if mode == GUILD {
        "eco_raid_mode_guild"
    } else {
        "eco_raid_mode_clan"
    }
}

/// What the form leaves out: the points are off without a module to take them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeptValues<'a> {
    team_mode: &'a str,
    repeatable: bool,
    reward_clan_points: i64,
}

impl Scope {
    fn both(is_team: bool) -> [Self; 2] {
        let scope = |id, label, description, is_picked| Self {
            id,
            label: text(label),
            description: text(description),
            is_picked,
        };
        [
            scope(
                "MEMBER",
                "eco_quest_scope_member",
                "eco_quest_scope_member_desc",
                !is_team,
            ),
            scope(
                TEAM,
                "eco_quest_scope_team",
                "eco_quest_scope_team_desc",
                is_team,
            ),
        ]
    }
}

impl<'a> Form<'a> {
    pub(super) fn of(
        edited: Option<&'a Quest>,
        known_objectives: &[String],
        known: &Known,
    ) -> Self {
        let config = known.config;
        let is_team = edited.is_some_and(Quest::is_team);
        let mode = match edited {
            Some(quest) => quest.team_mode.as_str(),
            // The one that would be refused isn't offered first.
            None if !config.clans_enabled && config.guilds_enabled => GUILD,
            None => CLAN,
        };
        let points = edited.map_or(0, |quest| quest.reward_clan_points);
        let is_repeatable = edited.is_some_and(|quest| quest.repeatable);
        let others = KeptValues {
            team_mode: mode,
            repeatable: is_repeatable,
            reward_clan_points: points,
        };
        let mode_of = |id: &str, is_on: bool| Mode {
            option: SelectOption::of(id, mode_name(id), id == mode),
            is_off: !is_on,
        };
        Self {
            title: edited.map_or_else(
                || text("eco_quest_modal_create"),
                |quest| text_with("eco_quest_modal_edit", &[("name", &quest.name)]),
            ),
            saves: format!("{}/quests/save", known.home),
            kept: kept(edited.map(|quest| quest.id.as_str()), others),
            name: edited.map_or("", |quest| &quest.name),
            emoji: edited.map_or("📜", |quest| &quest.emoji),
            description: edited.map_or("", |quest| &quest.description),
            scopes: Scope::both(is_team),
            is_team,
            modes: [
                mode_of(CLAN, config.clans_enabled),
                mode_of(GUILD, config.guilds_enabled),
            ],
            is_by_guilds: mode == GUILD,
            objectives: groups(
                known_objectives,
                edited.map_or("", |quest| quest.objective.as_str()),
            ),
            target: edited.map_or(10, |quest| quest.target),
            hours: edited.map_or(24, |quest| quest.window_hours),
            xp: edited.map_or(50, |quest| quest.reward_xp),
            coins: edited.map_or(100, |quest| quest.reward_coins),
            coins_label: known.coins_label(),
            points,
            are_clans_on: config.clans_enabled,
            are_guilds_on: config.guilds_enabled,
            is_repeatable,
            is_on: edited.is_none_or(|quest| quest.enabled),
            emojis: Emojis::of(known.visit.guild_id()),
        }
    }
}

/// The objectives the bot knows, the others last.
fn groups(known: &[String], picked: &str) -> Vec<Group> {
    let group = |label: &str, objectives: Vec<&str>| Group {
        label: text(label),
        objectives: objectives
            .into_iter()
            .map(|id| SelectOption {
                value: id.to_owned(),
                label: objectives::name_of(id),
                picked: id == picked,
            })
            .collect(),
    };
    let is_known = |id: &&str| known.iter().any(|other| other == id);
    let is_of_the_game = |id: &&str| {
        let mut groups = OBJECTIVES.iter();
        groups.any(|(_, objectives)| objectives.contains(id))
    };
    let others = known
        .iter()
        .map(String::as_str)
        .filter(|id| !is_of_the_game(id))
        .collect();
    OBJECTIVES
        .iter()
        .map(|(label, objectives)| {
            group(label, objectives.iter().copied().filter(is_known).collect())
        })
        .chain([group("eco_quest_group_other", others)])
        .filter(|group| !group.objectives.is_empty())
        .collect()
}
