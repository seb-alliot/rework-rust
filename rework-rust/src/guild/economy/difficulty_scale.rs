//! What the difficulty of a server multiplies in its game, and within which
//! limits.
// Bot: rpgDifficultyPolicy.ts.
use crate::entities::rpg_monster::{Column, Model};

pub(super) const DIFFICULTIES: [&str; 3] = ["EASY", "NORMAL", "HARD"];
/// The shipped game as it is.
pub(super) const USUAL: &str = "NORMAL";

/// What a difficulty multiplies a value by; the usual one leaves it as it is.
#[derive(Clone, Copy)]
pub(super) struct Factors {
    easy: f64,
    hard: f64,
}

pub(super) const DROP_CHANCE: Factors = Factors {
    easy: 1.25,
    hard: 0.8,
};
pub(super) const COINS: Factors = Factors {
    easy: 0.9,
    hard: 1.35,
};
pub(super) const RESPAWN: Factors = Factors {
    easy: 0.7,
    hard: 1.5,
};
pub(super) const PRICE: Factors = Factors {
    easy: 0.8,
    hard: 1.25,
};

/// The part of the difficulty a monster of the first level takes, and the
/// level that takes it whole.
const LEAST_WEIGHT: f64 = 0.45;
const WHOLE_AT_LEVEL: f64 = 20.0;

impl Factors {
    /// The factor at `level`: who starts playing meets the difficulty softened.
    pub(super) fn at(self, difficulty: &str, level: i32) -> f64 {
        let factor = match difficulty {
            "EASY" => self.easy,
            "HARD" => self.hard,
            _ => 1.0,
        };
        let progress = (f64::from(level) - 1.0) / (WHOLE_AT_LEVEL - 1.0);
        let weight = LEAST_WEIGHT + (1.0 - LEAST_WEIGHT) * progress.clamp(0.0, 1.0);
        1.0 + (factor - 1.0) * weight
    }
}

/// From a difficulty to another. Going through the ratio of both keeps what
/// was changed by hand, and choosing the same one twice changes nothing.
#[derive(Clone, Copy)]
pub(super) struct Move<'a> {
    pub from: &'a str,
    pub to: &'a str,
}

impl Move<'_> {
    pub(super) fn ratio(self, factors: Factors, level: i32) -> f64 {
        factors.at(self.to, level) / factors.at(self.from, level)
    }

    /// `value` at the new difficulty, whole and within `limits`.
    pub(super) fn whole(self, value: i32, factors: Factors, level: i32, limits: (f64, f64)) -> i32 {
        rounded(f64::from(value) * self.ratio(factors, level)).clamp(limits.0, limits.1) as i32
    }
}

/// A statistic of a monster.
pub(super) struct Statistic {
    pub name: &'static str,
    pub column: Column,
    pub of: fn(&Model) -> i32,
    pub factors: Factors,
    pub limits: (f64, f64),
}

pub(super) const STATISTICS: [Statistic; 6] = [
    Statistic {
        name: "health",
        column: Column::Health,
        of: |monster| monster.health,
        factors: Factors {
            easy: 0.65,
            hard: 1.6,
        },
        limits: (1.0, 1_000_000_000.0),
    },
    Statistic {
        name: "attack",
        column: Column::Attack,
        of: |monster| monster.attack,
        factors: Factors {
            easy: 0.7,
            hard: 1.35,
        },
        limits: (0.0, 1_000_000.0),
    },
    Statistic {
        name: "defense",
        column: Column::Defense,
        of: |monster| monster.defense,
        factors: Factors {
            easy: 0.6,
            hard: 1.5,
        },
        limits: (0.0, 1_000_000.0),
    },
    Statistic {
        name: "speed",
        column: Column::Speed,
        of: |monster| monster.speed,
        factors: Factors {
            easy: 0.9,
            hard: 1.1,
        },
        limits: (0.0, 1_000_000.0),
    },
    Statistic {
        name: "xpReward",
        column: Column::XpReward,
        of: |monster| monster.xp_reward,
        factors: Factors {
            easy: 0.9,
            hard: 1.4,
        },
        limits: (0.0, 1_000_000.0),
    },
    Statistic {
        name: "coinReward",
        column: Column::CoinReward,
        of: |monster| monster.coin_reward,
        factors: COINS,
        limits: (0.0, 1_000_000.0),
    },
];

/// Rounded as JavaScript does, a half going up.
pub(super) fn rounded(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// The known difficulty `stored` names, the usual one otherwise.
pub(super) fn known(stored: &str) -> &'static str {
    let known = DIFFICULTIES.into_iter().find(|known| *known == stored);
    known.unwrap_or(USUAL)
}
