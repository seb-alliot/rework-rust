//! How much XP a level asks for, as `packages/shared/src/leveling/curve.ts` counts
//! it, and the notches of the simple settings. `progression.js` counts the same.
use runique::prelude::*;

use super::answer::Config;

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelCurve {
    pub base_xp: i64,
    pub linear_xp: i64,
    pub exponent: f64,
    /// 0 for none.
    pub max_level: i64,
}

pub const USUAL: LevelCurve = LevelCurve {
    base_xp: 100,
    linear_xp: 200,
    exponent: 2.0,
    max_level: 0,
};

impl LevelCurve {
    /// The XP at which the level `level` is left: reached at the one before.
    pub fn xp_for(&self, level: i64) -> i64 {
        if level < 0 {
            return 0;
        }
        let level = if self.max_level > 0 {
            level.min(self.max_level)
        } else {
            level
        } as f64;
        (self.base_xp as f64 * level.powf(self.exponent) + self.linear_xp as f64 * level).round()
            as i64
    }
}

/// What a member earns.
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gains {
    pub xp_min: i64,
    pub xp_max: i64,
    pub cooldown_seconds: i64,
    pub vocal_xp_per_min: i64,
}

impl Gains {
    const fn new(xp_min: i64, xp_max: i64, cooldown_seconds: i64, vocal_xp_per_min: i64) -> Self {
        Self {
            xp_min,
            xp_max,
            cooldown_seconds,
            vocal_xp_per_min,
        }
    }

    /// For who writes as often as it counts.
    pub fn by_hour(&self) -> i64 {
        let mean = (self.xp_min + self.xp_max) as f64 / 2.0;
        (mean * 3600.0 / self.cooldown_seconds.max(1) as f64).round() as i64
    }
}

pub const GAIN_STEPS: [Gains; 5] = [
    Gains::new(5, 10, 120, 2),
    Gains::new(10, 15, 90, 3),
    Gains::new(15, 25, 60, 5),
    Gains::new(25, 40, 45, 8),
    Gains::new(40, 60, 30, 12),
];

/// The usual curve times 0.35, 0.6, 1, 1.7 and 3.
#[derive(Clone, Copy, Serialize)]
pub struct Pace {
    #[serde(rename = "curveBaseXp")]
    pub base_xp: i64,
    #[serde(rename = "curveLinearXp")]
    pub linear_xp: i64,
}

const fn pace(base_xp: i64, linear_xp: i64) -> Pace {
    Pace { base_xp, linear_xp }
}

pub const PACE_STEPS: [Pace; 5] = [
    pace(35, 70),
    pace(60, 120),
    pace(100, 200),
    pace(170, 340),
    pace(300, 600),
];

pub const EXPONENT_STEPS: [f64; 5] = [1.2, 1.6, 2.0, 2.5, 3.0];

/// What a preset sets at once.
#[derive(Clone, Copy, PartialEq)]
pub struct Values {
    pub gains: Gains,
    pub curve: LevelCurve,
}

impl Values {
    pub fn of(config: &Config) -> Self {
        Self {
            gains: config.gains(),
            curve: config.curve(),
        }
    }

    /// Steps counted from 1.
    pub fn at(gains: usize, pace: usize, steepness: usize, max_level: i64) -> Self {
        let pace = PACE_STEPS[pace - 1];
        Self {
            gains: GAIN_STEPS[gains - 1],
            curve: LevelCurve {
                base_xp: pace.base_xp,
                linear_xp: pace.linear_xp,
                exponent: EXPONENT_STEPS[steepness - 1],
                max_level,
            },
        }
    }
}
