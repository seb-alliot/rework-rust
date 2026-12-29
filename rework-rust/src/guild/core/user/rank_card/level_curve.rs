//! The level an amount of XP gives on a server, as `leveling/curve.ts`: the
//! level written beside the XP can't be trusted after an import or a change
//! of the curve.
use runique::sea_orm::{self, DerivePartialModel};

use entities_progression::level_config;

/// No curve goes further, whatever XP was imported.
const HIGHEST_LEVEL: f64 = 1000.0;

/// What a server's settings say of its curve.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "level_config::Entity")]
pub struct CurveSettings {
    pub guild_id: String,
    curve_base_xp: i32,
    curve_linear_xp: i32,
    curve_exponent: f64,
    max_level: i32,
}

pub struct Curve {
    base_xp: f64,
    linear_xp: f64,
    exponent: f64,
    /// 0 for none.
    max_level: f64,
}

/// The curve of a server that never set its own.
pub const USUAL: Curve = Curve {
    base_xp: 100.0,
    linear_xp: 200.0,
    exponent: 2.0,
    max_level: 0.0,
};

/// As JavaScript rounds: a half goes up.
fn rounded(number: f64) -> f64 {
    (number + 0.5).floor()
}

impl Curve {
    /// A server's settings, brought back to what always rises.
    pub fn of(settings: &CurveSettings) -> Self {
        Self {
            base_xp: rounded(f64::from(settings.curve_base_xp).clamp(1.0, 10_000.0)),
            linear_xp: rounded(f64::from(settings.curve_linear_xp).clamp(0.0, 10_000.0)),
            exponent: settings.curve_exponent.clamp(1.0, 4.0),
            max_level: rounded(f64::from(settings.max_level).clamp(0.0, HIGHEST_LEVEL)),
        }
    }

    /// The XP a member needs in all to reach `level`.
    fn xp_for(&self, level: f64) -> f64 {
        let level = if self.max_level > 0.0 {
            level.min(self.max_level)
        } else {
            level
        };
        rounded(self.base_xp * level.powf(self.exponent) + self.linear_xp * level)
    }

    pub fn level_from(&self, xp: f64) -> f64 {
        if xp < 0.0 {
            return 0.0;
        }
        let ceiling = if self.max_level > 0.0 {
            self.max_level.min(HIGHEST_LEVEL)
        } else {
            HIGHEST_LEVEL
        };
        // The curve always rises: the first level the XP doesn't reach is looked
        // for by halves.
        let (mut lowest, mut highest) = (0, ceiling as u32);
        while lowest < highest {
            let level = u32::midpoint(lowest, highest);
            if xp >= self.xp_for(f64::from(level)) {
                lowest = level + 1;
            } else {
                highest = level;
            }
        }
        f64::from(lowest)
    }
}
