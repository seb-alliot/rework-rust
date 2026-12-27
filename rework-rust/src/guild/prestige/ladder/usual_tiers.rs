//! The tiers Kotbo offers, and those worked out from a curve.
use std::sync::LazyLock;

use super::{Curve, MOST_DIVISIONS, Tier};

pub(super) const ROMAN: [&str; 6] = ["", "I", "II", "III", "IV", "V"];

/// The families of the generated ladders, in order: key, name and colour.
const FAMILIES: [(&str, &str, &str); 20] = [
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

/// The usual ladder: six families of three divisions, then one tier above.
const USUAL_THRESHOLDS: [(usize, u8, i64); 19] = [
    (0, 1, 0),
    (0, 2, 250),
    (0, 3, 500),
    (1, 1, 800),
    (1, 2, 1150),
    (1, 3, 1550),
    (2, 1, 2000),
    (2, 2, 2500),
    (2, 3, 3050),
    (3, 1, 3650),
    (3, 2, 4300),
    (3, 3, 5000),
    (4, 1, 5800),
    (4, 2, 6700),
    (4, 3, 7700),
    (5, 1, 8800),
    (5, 2, 10000),
    (5, 3, 11300),
    (6, 0, 13000),
];

/// The ladder of a server that never changed it, and of the global ranking.
pub(crate) static USUAL_LADDER: LazyLock<Vec<Tier>> = LazyLock::new(|| {
    USUAL_THRESHOLDS
        .iter()
        .map(|&(family, division, min_rp)| {
            let (tier, label, color) = FAMILIES[family];
            let numbered = division > 0;
            Tier {
                key: if numbered {
                    format!("{tier}_{division}")
                } else {
                    tier.to_string()
                },
                tier: tier.to_string(),
                division,
                name: if numbered {
                    format!("{label} {}", ROMAN[usize::from(division)])
                } else {
                    label.to_string()
                },
                min_rp,
                color: color.to_string(),
            }
        })
        .collect()
});

/// The family at `index`: beyond the list, a numbered one.
fn family_at(index: usize) -> (String, String, &'static str) {
    match FAMILIES.get(index) {
        Some(&(tier, label, color)) => (tier.to_string(), label.to_string(), color),
        None => {
            let rank = index + 1;
            let color = FAMILIES[index % FAMILIES.len()].2;
            (
                format!("PRESTIGE_{rank}"),
                format!("Prestige {rank}"),
                color,
            )
        }
    }
}

/// A threshold on a round number: by 10, by 50 from 1 000, by 250 from 10 000.
fn rounded(threshold: f64) -> f64 {
    let step = if threshold >= 10_000.0 {
        250.0
    } else if threshold >= 1_000.0 {
        50.0
    } else {
        10.0
    };
    (threshold / step).round() * step
}

/// The ladder a curve draws, each of its settings within its limits.
pub(crate) fn generated(curve: &Curve) -> Vec<Tier> {
    let within = |setting: Option<f64>, usual: f64, lowest: f64, highest: f64| {
        setting.map_or(usual, |setting| setting.clamp(lowest, highest))
    };
    let tier_count = within(curve.tier_count, 19.0, 2.0, 30.0).round() as usize;
    let base_rp = within(curve.base_rp, 250.0, 10.0, 5000.0).round();
    let exponent = within(curve.exponent, 1.35, 1.0, 2.5);
    let divisions = within(curve.divisions, 3.0, 1.0, MOST_DIVISIONS).round() as usize;

    // With divisions, the last tier stands alone above the families.
    let has_apex = divisions > 1;
    let graded = if has_apex { tier_count - 1 } else { tier_count };
    let mut tiers = Vec::with_capacity(tier_count);
    let mut previous: i64 = -1;

    for index in 0..tier_count {
        let apex = has_apex && index == graded;
        let family = if apex {
            graded.div_ceil(divisions)
        } else {
            index / divisions
        };
        let division = if apex { 0 } else { index % divisions + 1 };
        let (tier, label, color) = family_at(family);

        let threshold = if index == 0 {
            0
        } else {
            rounded(base_rp * (index as f64).powf(exponent)) as i64
        };
        let min_rp = Ord::max(threshold, previous + 1);
        previous = min_rp;

        let numbered = division > 0 && has_apex;
        tiers.push(Tier {
            key: if numbered {
                format!("{tier}_{division}")
            } else {
                tier.clone()
            },
            name: if numbered {
                format!("{label} {}", ROMAN[division])
            } else {
                label
            },
            tier,
            division: if has_apex { division as u8 } else { 0 },
            min_rp,
            color: color.to_string(),
        });
    }
    tiers
}
