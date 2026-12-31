//! The creatures of the Tower. Their strength only follows the height, never
//! the player: two players on the same floor meet the same difficulty.
use runique::prelude::HashMap;

use super::stats::FourStats;
use crate::{
    chance::{
        SeededRng,
        js_numbers::{power, rounded, within},
    },
    tower::choices::{FoeRank, Trait},
};

pub const FOE_CRITICAL: f64 = 0.08;

/// A blow announced one turn ahead, then what it becomes when received on
/// guard.
pub const HEAVY_BLOW: f64 = 1.8;
pub const PARRIED_BLOW: f64 = 0.5;

/// Under this share of its health a guardian strikes harder.
pub const RAGE_THRESHOLD: f64 = 0.3;
pub const RAGE: f64 = 1.2;

const PLAIN: FourStats = FourStats {
    attack: 13.0,
    defense: 6.0,
    speed: 9.0,
    max_health: 70.0,
};

/// From this floor the creatures grow half as fast: the gear only follows a
/// straight line.
const GROWTH_KNEE: i32 = 25;
/// Slower than their strength, but no single relic outruns them for long.
const SPEED_GROWTH: f64 = 1.025;

const MOST_DODGE: f64 = 0.25;
/// How many times faster to reach it.
const FULL_DODGE_RATIO: f64 = 3.0;

impl FoeRank {
    const fn multipliers(self) -> FourStats {
        let (max_health, attack, defense, speed) = match self {
            Self::Combat => (1.0, 1.0, 1.0, 1.0),
            Self::Elite => (1.5, 1.25, 1.2, 1.05),
            Self::Boss => (2.6, 1.35, 1.3, 1.1),
        };
        FourStats {
            attack,
            defense,
            speed,
            max_health,
        }
    }

    /// How many blows between two heavy ones, 0 for never.
    pub const fn blows_between_heavy(self) -> i32 {
        match self {
            Self::Combat => 0,
            Self::Elite => 5,
            Self::Boss => 4,
        }
    }

    /// How many times the plain gold it leaves.
    pub(super) const fn gold(self) -> f64 {
        match self {
            Self::Combat => 1.0,
            Self::Elite => 2.0,
            Self::Boss => 4.0,
        }
    }

    pub const fn loot_chance(self) -> f64 {
        match self {
            Self::Combat => 0.05,
            Self::Elite => 0.2,
            Self::Boss => 0.45,
        }
    }
}

impl Trait {
    /// What it multiplies the numbers of a creature by.
    pub const fn multipliers(self) -> FourStats {
        let mut numbers = FourStats {
            attack: 1.0,
            defense: 1.0,
            speed: 1.0,
            max_health: 1.0,
        };
        match self {
            Self::Armored => {
                numbers.defense = 1.8;
                numbers.speed = 0.9;
            }
            Self::Swift => {
                numbers.speed = 1.6;
                numbers.max_health = 0.9;
            }
            Self::Berserk => {
                numbers.attack = 1.25;
                numbers.max_health = 0.85;
            }
            Self::Vampiric | Self::Thorny | Self::Regenerating => {}
        }
        numbers
    }
}

/// How many times stronger than on the first floor, at `growth` percent a
/// floor.
pub fn growth_at(level: i32, growth: i32) -> f64 {
    let floors = Ord::max(0, level - 1);
    let steep = Ord::min(floors, GROWTH_KNEE - 1);
    let growth = f64::from(growth);
    power(1.0 + growth / 100.0, steep) * power(1.0 + growth / 200.0, floors - steep)
}

pub fn foe_stats(level: i32, growth: i32, rank: FoeRank) -> FourStats {
    let growth = growth_at(level, growth);
    let times = rank.multipliers();
    let pace = power(SPEED_GROWTH, Ord::max(0, level - 1));
    FourStats {
        attack: rounded(PLAIN.attack * growth * times.attack),
        defense: rounded(PLAIN.defense * growth * times.defense),
        speed: rounded(PLAIN.speed * pace * times.speed),
        max_health: rounded(PLAIN.max_health * growth * times.max_health),
    }
}

/// The chance to dodge someone slower.
pub fn dodge_chance(own_speed: f64, other_speed: f64) -> f64 {
    if other_speed <= 0.0 || own_speed <= other_speed {
        return 0.0;
    }
    let ratio = own_speed / other_speed;
    MOST_DODGE.min((ratio - 1.0) / (FULL_DODGE_RATIO - 1.0) * MOST_DODGE)
}

/// A creature of the bestiary, and how it fights.
#[derive(Clone, Debug)]
pub struct Foe {
    pub name: String,
    pub emoji: String,
    pub shape: Option<FourStats>,
}

/// How a creature shares its strength out: a golem is tougher and slower, an
/// assassin frailer and sharper, and neither is stronger than the other.
pub fn shape_of(creature: &FourStats) -> FourStats {
    let ratio = |number: f64, plain: f64| number.max(0.01) / plain;
    let bounded = |number: f64| within(number, 0.7, 1.4);
    let health = ratio(creature.max_health, PLAIN.max_health);
    let attack = ratio(creature.attack, PLAIN.attack);
    let defense = ratio(creature.defense, PLAIN.defense);
    let mean = (health * attack * defense).cbrt();
    let health = bounded(health / mean);
    let attack = bounded(attack / mean);
    let defense = bounded(defense / mean);
    let whole = (health * attack * defense).cbrt();
    FourStats {
        attack: attack / whole,
        defense: defense / whole,
        speed: within(ratio(creature.speed, PLAIN.speed) / mean, 0.8, 1.3),
        max_health: health / whole,
    }
}

/// The creatures a climb may meet.
#[derive(Clone, Debug, Default)]
pub struct FoePool {
    pub monsters: Vec<Foe>,
    pub guardians: Vec<Foe>,
    /// The whole bestiary, those switched off included: a room may ask for any
    /// of them.
    pub by_name: HashMap<String, Foe>,
}

/// Those of a server without any creature.
const SPARE_MONSTERS: [&str; 5] = [
    "Gobelin des marches",
    "Squelette gardien",
    "Limace de pierre",
    "Chauve-souris d'écho",
    "Araignée des combles",
];
const SPARE_GUARDIANS: [&str; 3] = ["Gardien de l'étage", "Liche de la Tour", "Golem d'airain"];

impl FoePool {
    /// One of the creatures of this rank.
    pub fn drawn(&self, rank: FoeRank, luck: &mut SeededRng) -> Foe {
        let is_guardian = rank == FoeRank::Boss;
        let known = if is_guardian {
            &self.guardians
        } else {
            &self.monsters
        };
        if let Some(foe) = known.first() {
            return luck.pick(known).unwrap_or(foe).clone();
        }
        let name = if is_guardian {
            luck.one_of(SPARE_GUARDIANS)
        } else {
            luck.one_of(SPARE_MONSTERS)
        };
        Foe {
            name: name.to_string(),
            emoji: String::new(),
            shape: None,
        }
    }
}
