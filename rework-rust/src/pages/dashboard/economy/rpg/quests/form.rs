//! The form of a quest.
use runique::prelude::{serde_json::json, *};

use super::{CLAN, GUILD, Quest, TEAM};
use crate::Known;
use page_quests::objectives;
use pages_core::dashboard::shared::{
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
pub(super) struct Form {
    title: String,
    saves: String,
    kept: String,
    pub(super) name: String,
    pub(super) emoji: String,
    pub(super) description: String,
    scopes: Vec<Scope>,
    is_team: bool,
    modes: Vec<Mode>,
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

impl Form {
    pub(super) fn of(edited: Option<&Quest>, known_objectives: &[String], known: &Known) -> Self {
        let config = known.config;
        let is_team = edited.is_some_and(Quest::is_team);
        let mode = match edited {
            Some(quest) => quest.team_mode.as_str(),
            // The one that would be refused isn't offered first.
            None if !config.clans_enabled && config.guilds_enabled => GUILD,
            None => CLAN,
        };
        let points = edited.map_or(0, |quest| quest.reward_clan_points);
        // What the form leaves out: the points are off without a module to take them.
        let mut kept = json!({
            "teamMode": mode,
            "repeatable": edited.is_some_and(|quest| quest.repeatable),
            "rewardClanPoints": points,
        });
        if let Some(quest) = edited {
            kept["id"] = json!(quest.id);
        }
        let scope = |id, label, description, is_picked| Scope {
            id,
            label: text(label),
            description: text(description),
            is_picked,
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
            kept: kept.to_string(),
            name: edited.map(|quest| quest.name.clone()).unwrap_or_default(),
            emoji: edited.map_or_else(|| "📜".to_owned(), |quest| quest.emoji.clone()),
            description: edited
                .map(|quest| quest.description.clone())
                .unwrap_or_default(),
            scopes: vec![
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
            ],
            is_team,
            modes: vec![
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
            is_repeatable: edited.is_some_and(|quest| quest.repeatable),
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
    let of_the_game: Vec<&str> = OBJECTIVES
        .iter()
        .flat_map(|(_, objectives)| *objectives)
        .copied()
        .collect();
    let others = known
        .iter()
        .map(String::as_str)
        .filter(|id| !of_the_game.contains(id))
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
