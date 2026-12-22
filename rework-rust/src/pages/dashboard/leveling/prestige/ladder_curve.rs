//! The ladder a curve draws, and the notches of the simple settings. Counted as
//! the bot does: `packages/shared/src/ranked/ladderCurve.ts` and `presets.ts`.
use super::answer::{Config, Tier};

/// What a server has before it picks a curve.
pub const USUAL: Curve = Curve {
    tier_count: 19,
    base_rp: 250,
    exponent: 1.35,
    divisions: 3,
};
pub const TIER_COUNTS: (i64, i64) = (2, 30);
pub const BASE_RPS: (i64, i64) = (10, 5_000);
pub const EXPONENTS: (f64, f64) = (1.0, 2.5);
const DIVISIONS: (i64, i64) = (1, 5);

/// The notches of the pace of the gains: points for each XP, for a reaction,
/// reactions counted in a day, ceiling of a day.
pub const GAIN_STEPS: [(f64, i64, i64, i64); 5] = [
    (0.15, 1, 10, 0),
    (0.25, 2, 15, 0),
    (0.35, 2, 15, 0),
    (0.5, 3, 25, 0),
    (0.75, 5, 40, 0),
];
/// The notches of the width of the tiers: the points the second one asks for.
pub const PACE_STEPS: [i64; 5] = [100, 175, 250, 400, 650];
/// The notches of how much the tiers widen.
pub const STEEPNESS_STEPS: [f64; 5] = [1.0, 1.2, 1.35, 1.6, 2.0];

/// The families of tiers, from the first: its key, its name, its color.
pub const FAMILIES: [(&str, &str, &str); 20] = [
    ("BRONZE", "Bronze", "#c07c42"),
    ("SILVER", "Silver", "#9aa5b1"),
    ("GOLD", "Gold", "#e0b341"),
    ("PLATINUM", "Platinum", "#57c9d5"),
    ("EMERALD", "Emerald", "#22c55e"),
    ("DIAMOND", "Diamond", "#8b7cf6"),
    ("MASTER", "Master", "#ec4899"),
    ("GRANDMASTER", "Grandmaster", "#f97316"),
    ("CHAMPION", "Champion", "#ef4444"),
    ("LEGEND", "Legend", "#facc15"),
    ("MYTHIC", "Mythic", "#a855f7"),
    ("ETERNAL", "Eternal", "#14b8a6"),
    ("RADIANT", "Radiant", "#f43f5e"),
    ("CELESTIAL", "Celestial", "#38bdf8"),
    ("ASCENDANT", "Ascendant", "#84cc16"),
    ("IMMORTAL", "Immortal", "#fb7185"),
    ("TITAN", "Titan", "#0ea5e9"),
    ("ORACLE", "Oracle", "#c084fc"),
    ("PHOENIX", "Phoenix", "#fb923c"),
    ("NOVA", "Nova", "#2dd4bf"),
];
const ROMAN: [&str; 6] = ["", "I", "II", "III", "IV", "V"];

/// What draws a ladder.
#[derive(Clone, Copy, PartialEq)]
pub struct Curve {
    /// As many roles for the server to keep.
    pub tier_count: i64,
    /// The points the second tier asks for.
    pub base_rp: i64,
    /// 1 for tiers as wide as each other.
    pub exponent: f64,
    /// Tiers that share a name: Bronze I, II and III.
    pub divisions: i64,
}

impl Curve {
    pub fn of(config: &Config) -> Self {
        Self {
            tier_count: config.ladder_tier_count,
            base_rp: config.ladder_base_rp,
            exponent: config.ladder_exponent,
            divisions: config.ladder_divisions,
        }
    }

    /// Within what the bot accepts.
    fn bounded(self) -> Self {
        Self {
            tier_count: self.tier_count.clamp(TIER_COUNTS.0, TIER_COUNTS.1),
            base_rp: self.base_rp.clamp(BASE_RPS.0, BASE_RPS.1),
            exponent: if self.exponent.is_finite() {
                self.exponent.clamp(EXPONENTS.0, EXPONENTS.1)
            } else {
                USUAL.exponent
            },
            divisions: self.divisions.clamp(DIVISIONS.0, DIVISIONS.1),
        }
    }

    /// Its tiers, the lowest first. The last has no division, when the others
    /// have: the top stands apart.
    pub fn ladder(self) -> Vec<Tier> {
        let curve = self.bounded();
        let has_apex = curve.divisions > 1;
        let graded = curve.tier_count - i64::from(has_apex);
        let mut ladder = Vec::with_capacity(curve.tier_count as usize);
        let mut previous = -1;
        for index in 0..curve.tier_count {
            let is_apex = has_apex && index == graded;
            let family = if is_apex {
                (graded + curve.divisions - 1) / curve.divisions
            } else {
                index / curve.divisions
            };
            let division = if is_apex || curve.divisions == 1 {
                0
            } else {
                index % curve.divisions + 1
            };
            let (key, name, color) = family_at(family as usize);
            let asked = if index == 0 {
                0
            } else {
                rounded(curve.base_rp as f64 * (index as f64).powf(curve.exponent))
            };
            // Never as low as the one before, whatever the rounding.
            let min_rp = asked.max(previous + 1);
            previous = min_rp;
            ladder.push(if division > 0 {
                Tier {
                    key: format!("{key}_{division}"),
                    name: format!("{name} {}", ROMAN[division as usize]),
                    min_rp,
                    color: color.to_string(),
                }
            } else {
                Tier {
                    key,
                    name,
                    min_rp,
                    color: color.to_string(),
                }
            });
        }
        ladder
    }

    /// The points its top asks for.
    pub fn apex(self) -> i64 {
        self.ladder().last().map_or(0, |tier| tier.min_rp)
    }

    /// Whether `ladder` is the one it draws: one set tier by tier is on no curve.
    pub fn draws(self, ladder: &[Tier]) -> bool {
        let drawn = self.ladder();
        drawn.len() == ladder.len()
            && drawn
                .iter()
                .zip(ladder)
                .all(|(drawn, tier)| drawn.key == tier.key && drawn.min_rp == tier.min_rp)
    }
}

/// Past the list, a numbered family: a second Bronze would make two tiers
/// look the same.
fn family_at(index: usize) -> (String, String, &'static str) {
    match FAMILIES.get(index) {
        Some((key, name, color)) => (key.to_string(), name.to_string(), color),
        None => (
            format!("PRESTIGE_{}", index + 1),
            format!("Prestige {}", index + 1),
            FAMILIES[index % FAMILIES.len()].2,
        ),
    }
}

/// A threshold easy to remember.
fn rounded(value: f64) -> i64 {
    let step = if value >= 10_000.0 {
        250.0
    } else if value >= 1_000.0 {
        50.0
    } else {
        10.0
    };
    ((value / step).round() * step) as i64
}

/// What a preset sets.
#[derive(Clone, Copy, PartialEq)]
pub struct Values {
    pub rp_per_xp: f64,
    pub reaction_rp: i64,
    pub reaction_daily_cap: i64,
    pub daily_rp_cap: i64,
    pub curve: Curve,
    pub decay_enabled: bool,
    pub streak_enabled: bool,
}

impl Values {
    pub fn of(config: &Config) -> Self {
        Self {
            rp_per_xp: config.rp_per_xp,
            reaction_rp: config.reaction_rp,
            reaction_daily_cap: config.reaction_daily_cap,
            daily_rp_cap: config.daily_rp_cap,
            curve: Curve::of(config),
            decay_enabled: config.decay_enabled,
            streak_enabled: config.streak_enabled,
        }
    }
}
