//! The ladder of a server: the tiers its members climb with their prestige
//! points, as `@kotbo/shared` (`ranked/ladder.ts`, `ranked/ladderCurve.ts`)
//! normalises and generates it.
mod usual_tiers;

use std::borrow::Cow;

use runique::prelude::{serde_json::Value, *};

use base_writing::sent_values::{cut_text, number};
use entities_progression::ranked_config;
use usual_tiers::ROMAN;

use base_writing::format::is_hex_color;
pub(super) use usual_tiers::{USUAL_LADDER, generated};

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tier {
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

/// The tiers of a server, or the usual ones.
pub type Ladder = Cow<'static, [Tier]>;

/// What draws a ladder; what isn't a number takes its usual value.
#[derive(Default)]
pub(super) struct Curve {
    pub tier_count: Option<f64>,
    pub base_rp: Option<f64>,
    pub exponent: Option<f64>,
    pub divisions: Option<f64>,
}

impl Curve {
    /// `{ tierCount, baseRp, exponent, divisions }`, as the page sends it.
    pub fn sent(curve: &Value) -> Self {
        let setting = |name: &str| number(curve.get(name));
        Self {
            tier_count: setting("tierCount"),
            base_rp: setting("baseRp"),
            exponent: setting("exponent"),
            divisions: setting("divisions"),
        }
    }
}

const MOST_DIVISIONS: f64 = 5.0;

const LONGEST_KEY: usize = 32;

const LONGEST_NAME: usize = 48;

/// The colour of a tier whose own can't be read.
const USUAL_COLOR: &str = "#9aa5b1";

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
pub(super) fn normalised(sent: Option<&Value>) -> Ladder {
    let Some(sent) = sent.and_then(Value::as_array) else {
        return Cow::Borrowed(&USUAL_LADDER);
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
            Some(name) => cut_text(name, LONGEST_NAME).to_string(),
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
        None => return Cow::Borrowed(&USUAL_LADDER),
    }
    Cow::Owned(tiers)
}

/// The points under which the tier `key` keeps its members from losing any:
/// 0 when the ladder no longer has that tier.
pub(super) fn floor_of(key: Option<&str>, ladder: &[Tier]) -> i64 {
    by_key(key, ladder).map_or(0, |tier| tier.min_rp)
}

/// The ladder in force: the server's own, else the usual one.
pub(super) fn in_force(settings: Option<&ranked_config::Model>) -> Ladder {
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
pub(super) fn place_on_ladder(points: i64, ladder: &[Tier]) -> Climb<'_> {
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
