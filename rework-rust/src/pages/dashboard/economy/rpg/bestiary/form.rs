//! The form of a creature.
use runique::prelude::*;

use super::{FULL_WEIGHT_AT, LEAST_WEIGHT, Loot, Monster, Read, listed_at};
use crate::{
    Known,
    figures::{Figure, REWARD},
    kept::kept,
    titles,
};
use dashboard_frame::economy::game_items::{self, NamedItem};
use guild_economy::formulaires::MOST_LOOT;
use page_difficulties::level;
use tools::{
    discord::emojis::Emojis,
    forms::form_choices::{Choice, with_missing_ids},
    writing::translated_texts::{day, text, text_with},
};

const USUAL_RESPAWN: i64 = 2;

#[derive(Serialize)]
pub struct Form<'a> {
    title: String,
    saves: String,
    /// Gives one more line.
    adds: String,
    kept: String,
    closes_to: String,
    name: &'a str,
    /// It is what finds the original again.
    is_name_locked: bool,
    emoji: &'a str,
    description: &'a str,
    figures: Vec<Figure>,
    is_boss: bool,
    respawn: i64,
    /// `None` without a module that takes them.
    points: Option<Points>,
    titles: Vec<Choice>,
    no_title: String,
    win_title: &'a str,
    has_first_kill: bool,
    /// Who already beat it.
    first_kill: Option<String>,
    first_kill_coins: i64,
    first_kill_xp: i64,
    first_kill_points: i64,
    first_kill_item: &'a str,
    first_kill_role: &'a str,
    first_kill_title: &'a str,
    coins_label: String,
    roles: Vec<Choice>,
    is_on: bool,
    items: Vec<NamedItem>,
    loot: Vec<Row<'a>>,
    most_loot: usize,
    emojis: Emojis,
}

#[derive(Serialize)]
struct Points {
    label: String,
    hint: String,
    value: i64,
}

#[derive(Serialize)]
struct Row<'a> {
    item: &'a str,
    emoji: &'a str,
    chance: i64,
    bonus: i64,
}

/// Health, attack, defense, speed, XP and coins.
type Stats = [i64; 6];

const BOSS_STATS: Stats = [300, 30, 18, 10, 200, 150];
const MONSTER_STATS: Stats = [40, 8, 4, 5, 20, 10];

/// Those of a new creature, at the difficulty `saved` like the others.
fn usual_stats(is_boss: bool, creature_level: i64, saved: &str) -> Stats {
    let level = level(saved);
    let progress = (creature_level - 1) as f64 / (FULL_WEIGHT_AT - 1) as f64;
    let least = LEAST_WEIGHT as f64 / 100.0;
    let weight = least + (1.0 - least) * progress.clamp(0.0, 1.0);
    let changes = [
        level.health,
        level.attack,
        level.defense,
        level.speed,
        level.xp,
        level.coins,
    ];
    let mut stats = if is_boss { BOSS_STATS } else { MONSTER_STATS };
    for (stat, change) in stats.iter_mut().zip(changes) {
        let factor = 1.0 + change as f64 / 100.0 * weight;
        *stat = (*stat as f64 * factor).round() as i64;
    }
    stats
}

/// What the form leaves out: a part that is off is sent as nothing.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct KeptValues<'a> {
    /// Its field is off when it is locked, and isn't sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    clan_points: i64,
    boss_respawn_hours: Option<i64>,
    first_kill_coin_reward: i64,
    first_kill_xp_reward: i64,
    first_kill_clan_points: i64,
    first_kill_item_name: Option<String>,
    first_kill_role_id: Option<String>,
    first_kill_title_id: Option<String>,
}

impl<'a> Form<'a> {
    pub(super) fn of(edited: Option<&'a Monster>, read: &Read, known: &Known) -> Self {
        let is_new_boss = known.asked.new.as_deref() == Some("boss");
        let is_boss = edited.map_or(is_new_boss, |monster| monster.is_boss);
        let id = edited.map(|monster| monster.id.as_str());
        let points = edited.map_or(0, |monster| monster.clan_points);
        let others = KeptValues {
            name: edited.map(|monster| monster.name.as_str()),
            clan_points: points,
            ..KeptValues::default()
        };
        let written = |read: fn(&Monster) -> &Option<String>| {
            let value = edited.and_then(|monster| read(monster).as_deref());
            value.unwrap_or_default()
        };
        let value = |read: fn(&Monster) -> i64| edited.map_or(0, read);
        let role = edited.and_then(|monster| monster.first_kill_role_id.as_deref());
        Self {
            title: edited.map_or_else(
                || text("eco_bestiary_modal_create"),
                |monster| text_with("eco_bestiary_modal_edit", &[("name", &monster.name)]),
            ),
            saves: format!("{}/monsters/save", known.home),
            adds: known.adds("monsters", id),
            kept: kept(id, others),
            closes_to: listed_at(known).0,
            name: edited.map_or("", |monster| &monster.name),
            is_name_locked: edited
                .is_some_and(|monster| monster.is_shipped() || monster.overrides_global),
            emoji: match edited {
                Some(monster) => &monster.emoji,
                None if is_boss => "👑",
                None => "👹",
            },
            description: edited.map_or("", |monster| &monster.description),
            figures: figures(edited, is_boss, known),
            is_boss,
            respawn: edited
                .and_then(|monster| monster.boss_respawn_hours)
                .unwrap_or(USUAL_RESPAWN),
            points: Points::of(points, known),
            titles: titles::choices(&read.titles),
            no_title: titles::none_picked(&read.titles),
            win_title: written(|monster| &monster.win_title_id),
            has_first_kill: edited.is_some_and(Monster::has_first_kill_reward),
            first_kill: edited.and_then(|monster| holder(monster, known)),
            first_kill_coins: value(|monster| monster.first_kill_coin_reward),
            first_kill_xp: value(|monster| monster.first_kill_xp_reward),
            first_kill_points: value(|monster| monster.first_kill_clan_points),
            first_kill_item: written(|monster| &monster.first_kill_item_name),
            first_kill_role: role.unwrap_or_default(),
            first_kill_title: written(|monster| &monster.first_kill_title_id),
            coins_label: known.coins_label(),
            roles: with_missing_ids(read.roles.clone(), role.into_iter(), "@"),
            is_on: edited.is_none_or(|monster| monster.enabled),
            items: game_items::by_name(read.items.iter(), edited.into_iter().flat_map(items_given)),
            loot: edited.map_or_else(Vec::new, |monster| {
                monster.drops.iter().map(Row::of).collect()
            }),
            most_loot: MOST_LOOT,
            emojis: Emojis::of(known.visit.guild_id()),
        }
    }
}

impl Points {
    fn of(value: i64, known: &Known) -> Option<Self> {
        let config = known.config;
        let is_by_guilds = config.is_by_guilds();
        config.has_teams(is_by_guilds).then(|| Self {
            label: text(if is_by_guilds {
                "eco_raid_reward_guild_xp"
            } else {
                "eco_bestiary_clan_points"
            }),
            hint: text(match (is_by_guilds, config.clan_points_from_rpg) {
                (true, _) => "eco_bestiary_guild_xp_hint",
                (false, true) => "eco_bestiary_clan_points_hint",
                (false, false) => "eco_bestiary_clan_points_off",
            }),
            value,
        })
    }
}

/// Who already beat it, and when.
fn holder(monster: &Monster, known: &Known) -> Option<String> {
    let first = monster.first_kill.as_ref()?;
    Some(text_with(
        "eco_bestiary_first_kill_holder",
        &[
            ("name", first.name()),
            ("date", &day(&first.at, &known.zone)),
        ],
    ))
}

/// The items it drops, then the one of its first kill.
fn items_given(monster: &Monster) -> impl Iterator<Item = &str> {
    let loot = monster.drops.iter().map(|loot| loot.item_name.as_str());
    let prize = monster.first_kill_item_name.as_deref();
    loot.chain(prize.filter(|name| !name.is_empty()))
}

impl<'a> Row<'a> {
    fn of(loot: &'a Loot) -> Self {
        Self {
            item: &loot.item_name,
            emoji: &loot.emoji,
            chance: loot.chance().max(1),
            bonus: loot.coin_bonus,
        }
    }
}

fn figures(edited: Option<&Monster>, is_boss: bool, known: &Known) -> Vec<Figure> {
    const MOST: i64 = 1_000_000;
    const MOST_HEALTH: i64 = 1_000_000_000;
    let creature_level = edited.map_or(if is_boss { 10 } else { 1 }, |monster| monster.level);
    let [health, attack, defense, speed, xp, coins] = match edited {
        Some(monster) => [
            monster.health,
            monster.attack,
            monster.defense,
            monster.speed,
            monster.xp_reward,
            monster.coin_reward,
        ],
        None => {
            let config = known.config;
            let saved = if is_boss {
                &config.boss_difficulty
            } else {
                &config.monster_difficulty
            };
            usual_stats(is_boss, creature_level, saved)
        }
    };
    vec![
        Figure::of("level", "eco_bestiary_level", creature_level, (1, MOST)),
        Figure::of("health", "eco_bestiary_health", health, (1, MOST_HEALTH)),
        Figure::of("attack", "eco_atk", attack, (0, MOST)),
        Figure::of("defense", "eco_def", defense, (0, MOST)),
        Figure::of("speed", "eco_spd", speed, (0, MOST)),
        Figure::of("xpReward", "eco_bestiary_xp_reward", xp, REWARD),
        Figure::labelled("coinReward", known.coins_label(), coins, REWARD),
    ]
}
