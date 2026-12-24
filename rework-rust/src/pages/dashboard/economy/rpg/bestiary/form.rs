//! The form of a creature.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{FULL_WEIGHT_AT, LEAST_WEIGHT, Loot, Monster};
use crate::formulaires::economy::role_playing::MOST_LOOT;
use crate::guild::economy;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    economy::{
        difficulties::level,
        game_items::{self, Items, NamedItem},
        rpg::{
            Known,
            figures::{Figure, REWARD},
            titles::{self, Title},
        },
    },
    shared::{
        emojis::Emojis,
        form_choices::{self, Choice, keeping},
        translated_texts::{day, text, text_with},
    },
};

const USUAL_RESPAWN: i64 = 2;

#[derive(Serialize)]
pub struct Form {
    title: String,
    saves: String,
    /// Gives one more line.
    adds: String,
    /// What the form leaves out: a part that is off is sent as nothing.
    kept: String,
    closes_to: String,
    name: String,
    /// It is what finds the original again.
    is_name_locked: bool,
    emoji: String,
    description: String,
    figures: Vec<Figure>,
    is_boss: bool,
    respawn: i64,
    /// `None` without a module that takes them.
    points: Option<Points>,
    titles: Vec<Choice>,
    no_title: String,
    win_title: String,
    has_first_kill: bool,
    /// Who already beat it.
    first_kill: Option<String>,
    first_kill_coins: i64,
    first_kill_xp: i64,
    first_kill_points: i64,
    first_kill_item: String,
    first_kill_role: String,
    first_kill_title: String,
    coins_label: String,
    roles: Vec<Choice>,
    is_on: bool,
    items: Vec<NamedItem>,
    loot: Vec<Row>,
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
struct Row {
    item: String,
    emoji: String,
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

impl Form {
    /// The one the address asks for.
    pub(super) async fn asked(
        monsters: &[Monster],
        titles: &[Title],
        address: &str,
        known: &Known<'_>,
    ) -> Option<Self> {
        let asked = known.asked;
        let edited = asked
            .edit
            .as_deref()
            .and_then(|id| monsters.iter().find(|monster| monster.id == id));
        if edited.is_none() && asked.new.is_none() {
            return None;
        }
        let is_boss = edited.map_or(asked.new.as_deref() == Some("boss"), |monster| {
            monster.is_boss
        });
        let (items, roles) = tokio::join!(
            read_answer::<Items>(economy::items::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
            form_choices::roles(known.visit),
        );
        let config = known.config;
        let is_by_guilds = config.is_by_guilds();
        let points = edited.map_or(0, |monster| monster.clan_points);
        let role = edited.and_then(|monster| monster.first_kill_role_id.clone());
        let mut kept = json!({
            "bossRespawnHours": null,
            "clanPoints": points,
            "firstKillCoinReward": 0,
            "firstKillXpReward": 0,
            "firstKillClanPoints": 0,
            "firstKillItemName": null,
            "firstKillRoleId": null,
            "firstKillTitleId": null,
        });
        if let Some(monster) = edited {
            kept["id"] = json!(monster.id);
            // The field is off when it is locked, and isn't sent.
            kept["name"] = json!(monster.name);
        }
        let written = |read: fn(&Monster) -> &Option<String>| {
            edited
                .and_then(|monster| read(monster).clone())
                .unwrap_or_default()
        };
        let value = |read: fn(&Monster) -> i64| edited.map_or(0, read);
        let items = items.map(|answer| answer.items).unwrap_or_default();
        let picked = edited.into_iter().flat_map(|monster| {
            let loot = monster.drops.iter().map(|loot| loot.item_name.as_str());
            let prize = monster.first_kill_item_name.as_deref();
            loot.chain(prize.filter(|name| !name.is_empty()))
        });
        Some(Self {
            title: edited.map_or_else(
                || text("eco_bestiary_modal_create"),
                |monster| text_with("eco_bestiary_modal_edit", &[("name", &monster.name)]),
            ),
            saves: format!("{}/monsters/save", known.home),
            adds: known.adds("monsters", edited.map(|monster| monster.id.as_str())),
            kept: kept.to_string(),
            closes_to: address.to_owned(),
            name: edited
                .map(|monster| monster.name.clone())
                .unwrap_or_default(),
            is_name_locked: edited
                .is_some_and(|monster| monster.is_shipped() || monster.overrides_global),
            emoji: match edited {
                Some(monster) => monster.emoji.clone(),
                None if is_boss => "👑".to_owned(),
                None => "👹".to_owned(),
            },
            description: edited
                .map(|monster| monster.description.clone())
                .unwrap_or_default(),
            figures: figures(edited, is_boss, known),
            is_boss,
            respawn: edited
                .and_then(|monster| monster.boss_respawn_hours)
                .unwrap_or(USUAL_RESPAWN),
            points: config.has_teams(is_by_guilds).then(|| Points {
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
                value: points,
            }),
            titles: titles::choices(titles),
            no_title: titles::none_picked(titles),
            win_title: written(|monster| &monster.win_title_id),
            has_first_kill: edited.is_some_and(Monster::has_first_kill_reward),
            first_kill: edited
                .and_then(|monster| monster.first_kill.as_ref())
                .map(|first| {
                    text_with(
                        "eco_bestiary_first_kill_holder",
                        &[
                            ("name", first.name()),
                            ("date", &day(&first.at, &known.zone)),
                        ],
                    )
                }),
            first_kill_coins: value(|monster| monster.first_kill_coin_reward),
            first_kill_xp: value(|monster| monster.first_kill_xp_reward),
            first_kill_points: value(|monster| monster.first_kill_clan_points),
            first_kill_item: written(|monster| &monster.first_kill_item_name),
            first_kill_role: role.clone().unwrap_or_default(),
            first_kill_title: written(|monster| &monster.first_kill_title_id),
            coins_label: known.coins_label(),
            roles: keeping(roles.unwrap_or_default(), &[&role], "@"),
            is_on: edited.is_none_or(|monster| monster.enabled),
            items: game_items::by_name(items.iter(), picked),
            loot: edited.map_or_else(Vec::new, |monster| {
                monster.drops.iter().map(Row::of).collect()
            }),
            most_loot: MOST_LOOT,
            emojis: Emojis::of(known.visit.guild_id()),
        })
    }
}

impl Row {
    fn of(loot: &Loot) -> Self {
        Self {
            item: loot.item_name.clone(),
            emoji: loot.emoji.clone(),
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
