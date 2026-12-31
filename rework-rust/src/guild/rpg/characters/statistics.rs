//! What a character is worth in a fight (`rpgStats.ts`). Its row only holds
//! its own numbers: the gear, the class and the rest are added at each read,
//! so that nothing drifts when a piece is taken off.
use runique::prelude::serde_json::Value;

use super::{bonuses::Bonuses, enchantments::add_written};
use crate::{
    chance::js_numbers::rounded,
    fighters::classes::{Modifiers, Passive, class},
};

const BASE_CRITICAL: f64 = 0.1;

const MOST_CRITICAL: f64 = 0.75;
const MOST_PIERCING: f64 = 1.0;
const MOST_REDUCTION: f64 = 0.9;
const MOST_LIFESTEAL: f64 = 0.5;
const MOST_THORNS: f64 = 0.5;

/// The level that opens each accessory slot.
const ACCESSORY_LEVELS: [i32; 3] = [1, 12, 24];

/// How many accessories someone of this level may wear.
pub fn open_accessories(level: i32) -> usize {
    ACCESSORY_LEVELS
        .iter()
        .filter(|open| level >= **open)
        .count()
}

/// The own numbers of a character: its levels and the points it spent.
#[derive(Clone, Copy, Debug)]
pub struct Character<'a> {
    pub attack: i32,
    pub defense: i32,
    pub speed: i32,
    pub max_health: i32,
    pub class: Option<&'a str>,
}

/// A piece worn, as it was forged.
#[derive(Clone, Copy, Debug)]
pub struct Piece<'a> {
    pub is_weapon: bool,
    pub attack: i32,
    pub defense: i32,
    pub speed: i32,
    pub max_health: i32,
    pub rarity: &'a str,
    /// From 0 to 10.
    pub upgrade: i32,
    /// The enchantments written on this copy.
    pub enchantments: Option<&'a Value>,
}

#[derive(Clone, Copy, Debug)]
pub struct Statistics {
    pub attack: f64,
    pub defense: f64,
    pub speed: f64,
    pub max_health: f64,
    pub critical_chance: f64,
    pub armor_piercing: f64,
    pub damage_reduction: f64,
    pub lifesteal: f64,
    pub thorns: f64,
}

/// What a number of a piece becomes once forged: 12 % more a level, and at
/// least one point.
pub fn forged(number: i32, upgrade: i32) -> f64 {
    let plain = f64::from(number);
    if number <= 0 || upgrade <= 0 {
        return plain;
    }
    let level = f64::from(upgrade);
    plain + level.max(rounded(plain * 0.12 * level))
}

/// The chance of a critical blow a weapon of this rarity adds.
fn critical_of(rarity: &str) -> f64 {
    match rarity {
        "UNCOMMON" => 0.02,
        "RARE" => 0.04,
        "EPIC" => 0.07,
        "LEGENDARY" => 0.12,
        _ => 0.0,
    }
}

/// The numbers of a character with what it wears, the weapon first, then the
/// armor and the accessories. `learnt` is what the tree, the village and the
/// title add.
pub fn statistics(character: &Character<'_>, worn: &[Piece<'_>], learnt: &Bonuses) -> Statistics {
    let class = class(character.class);
    let modifiers = class.map_or(Modifiers::NONE, |class| class.modifiers);
    let passive = class.map_or(Passive::NONE, |class| class.passive);
    let mut enchanted = Bonuses::NONE;
    for written in worn.iter().filter_map(|piece| piece.enchantments) {
        add_written(&mut enchanted, written);
    }

    // The class only multiplies the own numbers: a mage's staff must not be
    // multiplied a second time. The shares apply to the whole.
    let whole = |own: i32, modifier: f64, of: fn(&Piece<'_>) -> i32, flat: f64, share: f64| {
        let gear = worn.iter().map(|piece| forged(of(piece), piece.upgrade));
        let gear = gear.fold(0.0, |sum, number| sum + number);
        rounded((rounded(f64::from(own) * modifier) + gear + flat) * (1.0 + share))
    };
    let attack = whole(
        character.attack,
        modifiers.attack,
        |piece| piece.attack,
        enchanted.attack + learnt.attack,
        enchanted.attack_share + learnt.attack_share,
    );
    let defense = whole(
        character.defense,
        modifiers.defense,
        |piece| piece.defense,
        enchanted.defense + learnt.defense,
        enchanted.defense_share + learnt.defense_share,
    );
    let speed = whole(
        character.speed,
        modifiers.speed,
        |piece| piece.speed,
        enchanted.speed + learnt.speed,
        enchanted.speed_share + learnt.speed_share,
    );
    let max_health = whole(
        character.max_health,
        modifiers.max_health,
        |piece| piece.max_health,
        enchanted.max_health + learnt.max_health,
        enchanted.max_health_share + learnt.max_health_share,
    );
    let weapon = worn.iter().find(|piece| piece.is_weapon);
    let critical = BASE_CRITICAL
        + weapon.map_or(0.0, |weapon| critical_of(weapon.rarity))
        + passive.critical_chance
        + enchanted.critical_chance
        + learnt.critical_chance;
    let piercing = passive.armor_piercing + enchanted.armor_piercing + learnt.armor_piercing;
    let reduction = passive.damage_reduction + enchanted.damage_reduction + learnt.damage_reduction;
    Statistics {
        attack: attack.max(1.0),
        defense: defense.max(0.0),
        speed: speed.max(1.0),
        max_health: max_health.max(1.0),
        critical_chance: critical.min(MOST_CRITICAL),
        armor_piercing: piercing.min(MOST_PIERCING),
        damage_reduction: reduction.min(MOST_REDUCTION),
        lifesteal: (enchanted.lifesteal + learnt.lifesteal).min(MOST_LIFESTEAL),
        thorns: (enchanted.thorns + learnt.thorns).min(MOST_THORNS),
    }
}
