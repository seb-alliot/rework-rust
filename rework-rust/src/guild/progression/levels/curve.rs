//! The curve of the levels: how much XP each one asks, as `@kotbo/shared`
//! (`leveling/curve.ts`).

/// No level is counted beyond this one, whatever the XP.
const HIGHEST_LEVEL: i64 = 1000;

/// The settings of a curve, once safe to walk.
pub struct Curve {
    pub base_xp: f64,
    pub linear_xp: f64,
    pub exponent: f64,
    /// 0 for no ceiling.
    pub max_level: i64,
}

/// `sent` within its limits, `usual` when it isn't a number.
fn number_within(sent: Option<f64>, usual: f64, lowest: f64, highest: f64) -> f64 {
    sent.map_or(usual, |sent| sent.clamp(lowest, highest))
}

/// Rounds as JavaScript does: a half goes up.
fn rounded(number: f64) -> f64 {
    (number + 0.5).floor()
}

impl Default for Curve {
    /// The one of a server that chose none.
    fn default() -> Self {
        Self::normalised(None, None, None, None)
    }
}

impl Curve {
    /// Any curve brought back to settings safe to walk: it always climbs.
    pub fn normalised(
        base_xp: Option<f64>,
        linear_xp: Option<f64>,
        exponent: Option<f64>,
        max_level: Option<f64>,
    ) -> Self {
        Self {
            base_xp: rounded(number_within(base_xp, 100.0, 1.0, 10_000.0)),
            linear_xp: rounded(number_within(linear_xp, 200.0, 0.0, 10_000.0)),
            exponent: number_within(exponent, 2.0, 1.0, 4.0),
            max_level: rounded(number_within(max_level, 0.0, 0.0, 1000.0)) as i64,
        }
    }

    /// The whole XP it takes to reach `level`.
    pub fn xp_for(&self, level: i64) -> i64 {
        if level < 0 {
            return 0;
        }
        let capped = if self.max_level > 0 {
            Ord::min(level, self.max_level)
        } else {
            level
        } as f64;
        rounded(self.base_xp * capped.powf(self.exponent) + self.linear_xp * capped) as i64
    }

    /// The level `xp` gives.
    pub fn level_of(&self, xp: i64) -> i64 {
        if xp < 0 {
            return 0;
        }
        let ceiling = if self.max_level > 0 {
            Ord::min(self.max_level, HIGHEST_LEVEL)
        } else {
            HIGHEST_LEVEL
        };
        let mut level = 0;
        while level < ceiling && xp >= self.xp_for(level) {
            level += 1;
        }
        level
    }
}
