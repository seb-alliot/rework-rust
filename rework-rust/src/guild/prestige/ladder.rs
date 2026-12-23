//! The ladder of a server: the tiers its members climb with their prestige
//! points, as `@kotbo/shared` (`ranked/ladder.ts`, `ranked/ladderCurve.ts`)
//! normalises and generates it.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    common::sent_values::{cut, number},
    entities::ranked_config,
};

pub(super) struct Tier {
    /// What a member's row names its tier with.
    pub key: String,
    /// The family its divisions share.
    pub tier: String,
    /// 0 for a tier without divisions.
    pub division: u8,
    pub name: String,
    pub min_rp: i64,
    pub color: String,
}

impl Tier {
    pub fn shown(&self) -> Value {
        json!({
            "key": self.key,
            "tier": self.tier,
            "division": self.division,
            "name": self.name,
            "minRp": self.min_rp,
            "color": self.color,
        })
    }
}

const ROMAN: [&str; 6] = ["", "I", "II", "III", "IV", "V"];
const MOST_DIVISIONS: f64 = 5.0;
const LONGEST_KEY: usize = 32;
const LONGEST_NAME: usize = 48;
/// The colour of a tier whose own can't be read.
const USUAL_COLOR: &str = "#9aa5b1";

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
pub(super) fn usual() -> Vec<Tier> {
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
}

fn is_hex_color(text: &str) -> bool {
    text.len() == 7
        && text.starts_with('#')
        && text
            .bytes()
            .skip(1)
            .all(|letter| letter.is_ascii_hexdigit())
}

/// A key in capitals, digits and `_`, `otherwise` when nothing was sent.
fn key_from(sent: Option<&Value>, otherwise: String) -> String {
    let Some(sent) = sent.and_then(Value::as_str) else {
        return otherwise;
    };
    let cleaned: String = sent
        .trim()
        .to_uppercase()
        .encode_utf16()
        .take(LONGEST_KEY)
        .map(|unit| match u8::try_from(unit) {
            Ok(letter) if letter.is_ascii_uppercase() || letter.is_ascii_digit() => {
                char::from(letter)
            }
            _ => '_',
        })
        .collect();
    if cleaned.is_empty() {
        otherwise
    } else {
        cleaned
    }
}

/// Any ladder, stored or sent, made safe to walk: sorted, without two tiers at
/// the same points or under the same key, and starting at 0.
pub(super) fn normalised(sent: Option<&Value>) -> Vec<Tier> {
    let Some(sent) = sent.and_then(Value::as_array) else {
        return usual();
    };
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut seen_points: HashSet<i64> = HashSet::new();
    let mut tiers = Vec::new();

    for (index, item) in sent.iter().enumerate() {
        let Some(item) = item.as_object() else {
            continue;
        };
        let Some(points) = number(item.get("minRp")) else {
            continue;
        };
        let min_rp = points.floor().max(0.0) as i64;
        if seen_points.contains(&min_rp) {
            continue;
        }
        let tier = key_from(item.get("tier"), format!("TIER_{}", index + 1));
        let division = number(item.get("division"))
            .unwrap_or(0.0)
            .floor()
            .clamp(0.0, MOST_DIVISIONS) as u8;
        let numbered = if division > 0 {
            format!("{tier}_{division}")
        } else {
            tier.clone()
        };
        let key = key_from(item.get("key"), numbered);
        if seen_keys.contains(&key) {
            continue;
        }
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty());
        let name = match name {
            Some(name) => cut(name, LONGEST_NAME).to_string(),
            None if division > 0 => format!("{tier} {}", ROMAN[usize::from(division)]),
            None => tier.clone(),
        };
        let color = item
            .get("color")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|color| is_hex_color(color))
            .unwrap_or(USUAL_COLOR)
            .to_string();

        seen_keys.insert(key.clone());
        seen_points.insert(min_rp);
        tiers.push(Tier {
            key,
            tier,
            division,
            name,
            min_rp,
            color,
        });
    }

    tiers.sort_by_key(|tier| tier.min_rp);
    match tiers.first_mut() {
        // A member without points must still have a tier.
        Some(first) => first.min_rp = 0,
        None => return usual(),
    }
    tiers
}

/// A setting of the generator within its limits, `usual` when it isn't a
/// number.
fn setting(curve: Option<&Value>, name: &str, usual: f64, lowest: f64, highest: f64) -> f64 {
    number(curve.and_then(|curve| curve.get(name)))
        .map_or(usual, |sent| sent.clamp(lowest, highest))
}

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

/// The ladder a curve draws: `{ tierCount, baseRp, exponent, divisions }`.
pub(super) fn generated(curve: Option<&Value>) -> Vec<Tier> {
    let curve = curve.filter(|curve| curve.is_object());
    let tier_count = setting(curve, "tierCount", 19.0, 2.0, 30.0).round() as usize;
    let base_rp = setting(curve, "baseRp", 250.0, 10.0, 5000.0).round();
    let exponent = setting(curve, "exponent", 1.35, 1.0, 2.5);
    let divisions = setting(curve, "divisions", 3.0, 1.0, MOST_DIVISIONS).round() as usize;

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

/// The points under which the tier `key` keeps its members from losing any:
/// 0 when the ladder no longer has that tier.
pub(super) fn floor_of(key: Option<&str>, ladder: &[Tier]) -> i64 {
    by_key(key, ladder).map_or(0, |tier| tier.min_rp)
}

/// The ladder in force: the server's own, else the usual one.
pub(super) fn in_force(settings: Option<&ranked_config::Model>) -> Vec<Tier> {
    normalised(settings.and_then(|settings| settings.ladder.as_ref()))
}

/// The tier under the key `key`; `None` when the ladder no longer has it.
pub(super) fn by_key<'a>(key: Option<&str>, ladder: &'a [Tier]) -> Option<&'a Tier> {
    key.and_then(|key| ladder.iter().find(|tier| tier.key == key))
}

/// How far a member climbed.
pub(super) struct Climb<'a> {
    pub tier: &'a Tier,
    /// The tier above, `None` at the top.
    pub next: Option<&'a Tier>,
    /// How much of the way to the next tier is done, 100 at the top.
    pub percent: i64,
    pub points_left: i64,
}

/// Where `points` stand on a ladder, which always has a tier.
pub(super) fn climb(points: i64, ladder: &[Tier]) -> Climb<'_> {
    let points = Ord::max(0, points);
    let reached = ladder
        .iter()
        .take_while(|tier| points >= tier.min_rp)
        .count();
    let at = reached.saturating_sub(1);
    let tier = &ladder[at];
    let next = ladder.get(at + 1);
    let whole = next.map_or(0, |next| next.min_rp - tier.min_rp);
    let percent = if whole > 0 {
        let share = (points - tier.min_rp) as f64 / whole as f64 * 100.0;
        (share + 0.5).floor().clamp(0.0, 100.0) as i64
    } else {
        100
    };
    Climb {
        tier,
        next,
        percent,
        points_left: next.map_or(0, |next| Ord::max(0, next.min_rp - points)),
    }
}
