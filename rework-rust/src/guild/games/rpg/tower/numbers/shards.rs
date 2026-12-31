//! The shards a climb brings, what is kept of them, and what they buy for
//! every climb to come.
use std::collections::BTreeMap;

use super::stats::FourStats;
use crate::chance::js_numbers::{power, rounded};

/// Luck stays a nudge, whatever was bought.
pub const MOST_FORTUNE: f64 = 0.3;

/// The shards of a floor: more every ten floors, twice as many behind a
/// guardian.
pub fn floor_shards(floor: i32, plain: i32, is_guarded: bool) -> f64 {
    let times = if is_guarded { 2.0 } else { 1.0 };
    f64::from(plain) * (1.0 + f64::from(floor.div_euclid(10))) * times
}

/// How a climb ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Keeps this share of the shards, as a percentage.
    Dead { kept: i32 },
    /// Right after a guardian everything is kept.
    Left { kept: i32, is_safe: bool },
}

pub fn kept_shards(earned: f64, outcome: Outcome) -> f64 {
    match outcome {
        Outcome::Left { is_safe: true, .. } => earned,
        Outcome::Dead { kept } | Outcome::Left { kept, .. } => {
            (earned * f64::from(kept) / 100.0).floor()
        }
    }
}

/// The part of a gain that fits under the ceiling of the week, 0 for none.
pub fn under_weekly_cap(gain: f64, this_week: f64, cap: i32) -> f64 {
    if cap <= 0 {
        return gain;
    }
    gain.min(f64::from(cap) - this_week).max(0.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeEffect {
    Potion,
    Health,
    Attack,
    Defense,
    Speed,
    Critical,
    Gold,
    Fortune,
}

impl UpgradeEffect {
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "POTION" => Self::Potion,
            "HEALTH" => Self::Health,
            "ATTACK" => Self::Attack,
            "DEFENSE" => Self::Defense,
            "SPEED" => Self::Speed,
            "CRIT" => Self::Critical,
            "GOLD" => Self::Gold,
            "FORTUNE" => Self::Fortune,
            _ => return None,
        })
    }
}

/// An upgrade a server sells, and what a level of it gives.
pub struct Upgrade<'a> {
    pub id: &'a str,
    pub effect: UpgradeEffect,
    pub per_level: i32,
}

/// What every level bought gives.
#[derive(Clone, Copy, Debug, Default)]
pub struct UpgradeBonus {
    pub stats: FourStats,
    pub critical: f64,
    pub potions: i32,
    pub gold: f64,
    pub fortune: f64,
}

/// An upgrade switched off isn't sold any more, but its levels stay.
pub fn upgrade_bonus(upgrades: &[Upgrade<'_>], levels: &BTreeMap<String, i32>) -> UpgradeBonus {
    let mut bonus = UpgradeBonus::default();
    for upgrade in upgrades {
        let level = levels.get(upgrade.id).copied().unwrap_or(0);
        let gain = f64::from(upgrade.per_level) * f64::from(level);
        match upgrade.effect {
            UpgradeEffect::Potion => bonus.potions += upgrade.per_level * level,
            UpgradeEffect::Health => bonus.stats.max_health += gain / 100.0,
            UpgradeEffect::Attack => bonus.stats.attack += gain / 100.0,
            UpgradeEffect::Defense => bonus.stats.defense += gain / 100.0,
            UpgradeEffect::Speed => bonus.stats.speed += gain / 100.0,
            UpgradeEffect::Critical => bonus.critical += gain / 100.0,
            UpgradeEffect::Gold => bonus.gold += gain,
            UpgradeEffect::Fortune => bonus.fortune += gain / 100.0,
        }
    }
    bonus.fortune = bonus.fortune.min(MOST_FORTUNE);
    bonus
}

/// The price of the next level, each one `growth` percent dearer.
pub fn upgrade_price(plain: i32, growth: i32, level: i32) -> f64 {
    rounded(f64::from(plain) * power(1.0 + f64::from(growth) / 100.0, level))
}
