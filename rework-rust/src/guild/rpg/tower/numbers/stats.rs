//! The numbers a player climbs with. What the game gave them comes in through
//! a logarithm with a ceiling: a character a hundred times stronger only
//! enters with some tens of percents more.
use serde::{Deserialize, Serialize};

use super::{
    blessings::{BlessingEffect, Blessings},
    gear::GearSet,
};
use crate::{
    chance::js_numbers::{as_js, rounded},
    fighters::classes::{Modifiers, Passive},
};

/// The four numbers of a fighter.
#[derive(Clone, Copy, Debug, Default)]
pub struct FourStats {
    pub attack: f64,
    pub defense: f64,
    pub speed: f64,
    pub max_health: f64,
}

const BASE: FourStats = FourStats {
    attack: 20.0,
    defense: 10.0,
    speed: 10.0,
    max_health: 150.0,
};
const BASE_CRITICAL: f64 = 0.1;

/// A number ten times higher in the game gives 20 % more in the Tower.
const INHERIT_SLOPE: f64 = 0.2;
/// A title colours the Tower, it doesn't carry it.
const TITLE_SLOPE: f64 = 0.1;
const MOST_TITLE_CRITICAL: f64 = 0.1;

const MOST_CRITICAL: f64 = 0.6;
const MOST_LIFESTEAL: f64 = 0.5;
const MOST_THORNS: f64 = 0.5;
const MOST_REDUCTION: f64 = 0.6;
const MOST_PIERCING: f64 = 0.8;

/// What a climb starts with, frozen for its whole length.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreStats {
    #[serde(serialize_with = "as_js")]
    pub attack: f64,
    #[serde(serialize_with = "as_js")]
    pub defense: f64,
    #[serde(serialize_with = "as_js")]
    pub speed: f64,
    #[serde(serialize_with = "as_js")]
    pub max_health: f64,
    #[serde(rename = "critChance", serialize_with = "as_js")]
    pub critical_chance: f64,
    #[serde(serialize_with = "as_js")]
    pub armor_piercing: f64,
    #[serde(serialize_with = "as_js")]
    pub damage_reduction: f64,
    #[serde(serialize_with = "as_js")]
    pub lifesteal: f64,
    #[serde(serialize_with = "as_js")]
    pub thorns: f64,
}

/// What a player brings from the game.
#[derive(Clone, Copy, Debug, Default)]
pub struct Brought {
    /// The numbers of the character, equipment and tree included.
    pub character: FourStats,
    /// How much of them may come in, as a percentage: 0 brings nothing.
    pub character_cap: i32,
    /// What the title worn adds.
    pub title: FourStats,
    /// In points of percentage.
    pub title_critical: f64,
    pub title_cap: i32,
    /// What the upgrades bought with shards add, each a share.
    pub upgrades: FourStats,
    pub upgrades_critical: f64,
}

/// The share a number of the game gives: each time it is ten times higher adds
/// the same.
pub fn inherited_share(number: f64, base: f64, slope: f64, cap_percent: i32) -> f64 {
    if cap_percent <= 0 || number <= 0.0 || base <= 0.0 {
        return 0.0;
    }
    let share = slope * (1.0 + number / base).log10();
    share.min(f64::from(cap_percent) / 100.0)
}

/// The numbers a climb starts with. The class keeps its shape, which is who
/// the character is and not how strong they are.
pub fn entry_stats(modifiers: &Modifiers, passive: &Passive, brought: &Brought) -> CoreStats {
    let start = |base: f64, modifier: f64, own: f64, title: f64, upgrade: f64| {
        let own = inherited_share(own, base, INHERIT_SLOPE, brought.character_cap);
        let title = inherited_share(title, base, TITLE_SLOPE, brought.title_cap);
        rounded(base * modifier * (1.0 + own + title) * (1.0 + upgrade)).max(1.0)
    };
    let (own, title, upgrades) = (&brought.character, &brought.title, &brought.upgrades);
    let of_title = brought.title_critical.max(0.0) / 200.0;
    CoreStats {
        attack: start(
            BASE.attack,
            modifiers.attack,
            own.attack,
            title.attack,
            upgrades.attack,
        ),
        defense: start(
            BASE.defense,
            modifiers.defense,
            own.defense,
            title.defense,
            upgrades.defense,
        ),
        speed: start(
            BASE.speed,
            modifiers.speed,
            own.speed,
            title.speed,
            upgrades.speed,
        ),
        max_health: start(
            BASE.max_health,
            modifiers.max_health,
            own.max_health,
            title.max_health,
            upgrades.max_health,
        ),
        critical_chance: BASE_CRITICAL
            + passive.critical_chance
            + of_title.min(MOST_TITLE_CRITICAL)
            + brought.upgrades_critical,
        armor_piercing: passive.armor_piercing,
        damage_reduction: passive.damage_reduction,
        lifesteal: 0.0,
        thorns: 0.0,
    }
}

/// The numbers of a player in the middle of a climb.
#[derive(Clone, Copy, Debug)]
pub struct ClimbStats {
    pub core: CoreStats,
    /// The share of the full health given back after each victory.
    pub heal_after_fight: f64,
    /// The share of gold won on top.
    pub more_gold: f64,
    /// The turns taken off the wait of the skills.
    pub shorter_wait: i32,
}

/// The start of the climb, with the gear worn and the blessings received.
pub fn climb_stats(base: &CoreStats, gear: &GearSet, blessings: &Blessings) -> ClimbStats {
    let blessed = BlessingEffect::of_all(blessings);
    let sum = |of: fn(&super::gear::Gear) -> f64| {
        // From zero, piece by piece: the last digits depend on the order.
        gear.worn().fold(0.0, |total, piece| total + of(piece))
    };
    let grown = |base: f64, gear: f64, share: f64| rounded((base + gear) * (1.0 + share));
    let attack = grown(base.attack, sum(|piece| piece.attack), blessed.attack);
    let defense = grown(base.defense, sum(|piece| piece.defense), blessed.defense);
    let speed = grown(base.speed, sum(|piece| piece.speed), blessed.speed);
    let health = grown(
        base.max_health,
        sum(|piece| piece.max_health),
        blessed.max_health,
    );
    let critical = base.critical_chance + sum(|piece| piece.critical_chance) + blessed.critical;
    let lifesteal = base.lifesteal + sum(|piece| piece.lifesteal) + blessed.lifesteal;
    let thorns = base.thorns + sum(|piece| piece.thorns) + blessed.thorns;
    let piercing = base.armor_piercing + sum(|piece| piece.armor_piercing) + blessed.armor_piercing;
    ClimbStats {
        core: CoreStats {
            attack: attack.max(1.0),
            defense: defense.max(0.0),
            speed: speed.max(1.0),
            max_health: health.max(1.0),
            critical_chance: critical.min(MOST_CRITICAL),
            lifesteal: lifesteal.min(MOST_LIFESTEAL),
            thorns: thorns.min(MOST_THORNS),
            damage_reduction: (base.damage_reduction + blessed.damage_reduction)
                .min(MOST_REDUCTION),
            armor_piercing: piercing.min(MOST_PIERCING),
        },
        heal_after_fight: blessed.heal_after_fight,
        more_gold: blessed.gold,
        shorter_wait: blessed.shorter_wait,
    }
}
