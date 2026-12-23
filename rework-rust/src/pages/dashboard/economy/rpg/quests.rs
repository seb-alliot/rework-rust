//! What the players, or their teams, reach within a time to be rewarded. The quests
//! of `/quests` are the same ones, with their conditions: they are kept as they are.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::Known;
use crate::guild::economy::quests;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    economy::quests::objectives,
    shared::{
        discord_text::{Piece, pieces},
        emojis::Emojis,
        form_choices::SelectOption,
        translated_texts::{day_and_time, number, text, text_with},
    },
};

const TEAM: &str = "TEAM";
const CLAN: &str = "CLAN";
pub const GUILD: &str = "RPG_GUILD";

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

/// `/economy/quests`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    quests: Vec<Quest>,
    objectives: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quest {
    id: String,
    name: String,
    description: String,
    emoji: String,
    objective: String,
    target: i64,
    scope: String,
    team_mode: String,
    repeatable: bool,
    window_hours: i64,
    reward_coins: i64,
    reward_xp: i64,
    reward_clan_points: i64,
    enabled: bool,
    window_ends_at: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
pub struct QuestsTab {
    are_clans_off: bool,
    quests: Vec<Card>,
    form: Option<Form>,
}

#[derive(Serialize)]
struct Card {
    emoji: Vec<Piece>,
    name: String,
    description: String,
    badges: Vec<Badge>,
    goal: String,
    xp: Option<String>,
    coins: Option<String>,
    points: Option<Points>,
    ends: Option<String>,
    is_on: bool,
    edit: String,
    delete: String,
    question: String,
}

#[derive(Serialize)]
struct Badge {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Points {
    label: String,
    /// The module that takes them is off.
    is_dormant: bool,
}

#[derive(Serialize)]
struct Form {
    title: String,
    writes: String,
    kept: String,
    name: String,
    emoji: String,
    description: String,
    scopes: Vec<Scope>,
    is_team: bool,
    modes: Vec<Mode>,
    is_by_guilds: bool,
    objectives: Vec<Group>,
    target: i64,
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
struct Group {
    label: String,
    objectives: Vec<SelectOption>,
}

impl QuestsTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let answer = read_answer::<Answer>(quests::read(
            known.visit.engine(),
            known.visit.member.clone(),
        ))
        .await?;
        let edited = known
            .asked
            .edit
            .as_deref()
            .and_then(|id| answer.quests.iter().find(|quest| quest.id == id));
        let is_written = known.may_manage && (edited.is_some() || known.asked.new.is_some());
        Some(Self {
            are_clans_off: !known.config.clans_enabled,
            form: is_written.then(|| Form::of(edited, &answer.objectives, known)),
            quests: answer
                .quests
                .iter()
                .map(|quest| Card::of(quest, known))
                .collect(),
        })
    }
}

impl Quest {
    fn is_team(&self) -> bool {
        self.scope == TEAM
    }

    fn is_by_guilds(&self) -> bool {
        self.is_team() && self.team_mode == GUILD
    }
}

impl Card {
    fn of(quest: &Quest, known: &Known) -> Self {
        let badge = |name, tone| Badge {
            label: text(name),
            tone,
        };
        let mut badges = Vec::new();
        if quest.is_team() {
            badges.push(badge("eco_quest_scope_team", "primary"));
            badges.push(badge(mode_name(&quest.team_mode), "neutral"));
        } else {
            badges.push(badge("eco_quest_scope_member", "neutral"));
        }
        if quest.repeatable {
            badges.push(badge("eco_quest_badge_repeatable", "success"));
        }
        if !quest.enabled {
            badges.push(badge("eco_bestiary_badge_disabled", "danger"));
        }
        let given = |value: i64| (value > 0).then(|| format!("+{}", number(value)));
        let is_by_guilds = quest.is_by_guilds();
        Self {
            emoji: pieces(&quest.emoji),
            name: quest.name.clone(),
            description: quest.description.clone(),
            badges,
            goal: text_with(
                "eco_quest_goal",
                &[
                    ("target", &number(quest.target)),
                    ("objective", &objectives::name_of(&quest.objective)),
                    ("hours", &quest.window_hours.to_string()),
                ],
            ),
            xp: given(quest.reward_xp).map(|xp| format!("{} {xp}", text("eco_xp"))),
            coins: given(quest.reward_coins),
            points: (quest.reward_clan_points > 0).then(|| Points {
                label: points_label(quest.reward_clan_points, is_by_guilds),
                is_dormant: !known.config.has_teams(is_by_guilds),
            }),
            ends: quest.window_ends_at.as_ref().map(|date| {
                text_with(
                    "eco_quest_window_ends",
                    &[("date", &day_and_time(date, &known.zone))],
                )
            }),
            is_on: quest.enabled,
            edit: format!("{}?edit={}", known.address, quest.id),
            delete: format!("DELETE {}/quests/{}", known.api, quest.id),
            question: text_with("eco_quest_delete_confirm", &[("name", &quest.name)]),
        }
    }
}

/// What the teams earn: points of their clan, or the XP of their guild.
pub fn points_label(points: i64, is_by_guilds: bool) -> String {
    let name = if is_by_guilds {
        "eco_quest_guild_xp_short"
    } else {
        "eco_bestiary_clan_points_short"
    };
    text_with(name, &[("points", &number(points))])
}

fn mode_name(mode: &str) -> &'static str {
    if mode == GUILD {
        "eco_raid_mode_guild"
    } else {
        "eco_raid_mode_clan"
    }
}

impl Form {
    fn of(edited: Option<&Quest>, known_objectives: &[String], known: &Known) -> Self {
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
            writes: format!("POST {}/quests", known.api),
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
