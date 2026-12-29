//! Who leaves the clans that give, and for which one.
use std::cmp::Ordering;

use runique::prelude::{HashMap, HashSet, Serialize};

use super::activity::{Activity, Basis};

/// Who leaves a clan first.
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    LeastActive,
    MostActive,
    /// Drawn; the same seed draws the same list.
    Random,
}

impl Mode {
    /// The least active for an unknown word.
    pub fn named(name: Option<&str>) -> Self {
        match name {
            Some("most_active") => Self::MostActive,
            Some("random") => Self::Random,
            _ => Self::LeastActive,
        }
    }
}

/// Why a member stays, however active they are.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stays {
    MultiClan,
    SplitAccounts,
    Leader,
    OpenBet,
    Excluded,
    Protected,
}

/// Someone with all their accounts on the server.
pub struct Candidate {
    /// The account that holds the points.
    pub key: String,
    pub user_ids: Vec<String>,
    pub clan_id: String,
    pub activity: Activity,
    pub stays: Option<Stays>,
}

pub struct Move {
    pub key: String,
    pub to_clan_id: String,
}

pub struct Plan {
    pub moves: Vec<Move>,
    /// How many members each clan has once they are made.
    pub sizes: HashMap<String, usize>,
}

/// A number drawn from the member and the seed. It also parts those with the
/// same activity: by identifier, the oldest accounts would always leave.
fn drawn(key: &str, seed: i64) -> u32 {
    // As the bot: the seed is cut to 32 bits.
    let mut hash = 0x811c_9dc5_u32 ^ (seed as u32);
    for unit in key.encode_utf16() {
        hash ^= u32::from(unit);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x2c1b_3c6d);
    hash ^ (hash >> 12)
}

fn leaves_before(mode: Mode, seed: i64, a: &Candidate, b: &Candidate) -> Ordering {
    let by_draw = || drawn(&a.key, seed).cmp(&drawn(&b.key, seed));
    if mode == Mode::Random {
        return by_draw();
    }
    let is_unknown = |one: &Candidate| one.activity.basis == Basis::None;
    let by_rate = match mode {
        Mode::MostActive => b.activity.rate.total_cmp(&a.activity.rate),
        _ => a.activity.rate.total_cmp(&b.activity.rate),
    };
    // No point in two months says more than no point in three days.
    let by_days = match mode {
        Mode::LeastActive => b.activity.days.total_cmp(&a.activity.days),
        _ => Ordering::Equal,
    };
    is_unknown(a)
        .cmp(&is_unknown(b))
        .then(by_rate)
        .then(by_days)
        .then_with(by_draw)
}

/// The smallest clan to fill takes the next one to leave the largest of the
/// others, as long as that doesn't turn the gap the other way.
pub fn plan(
    sizes: HashMap<String, usize>,
    candidates: &[Candidate],
    targets: &HashSet<&str>,
    target_size: usize,
    mode: Mode,
    seed: i64,
) -> Plan {
    let mut sizes = sizes;
    let mut moves = Vec::new();
    // Who can leave each clan, the first to leave at the end.
    let mut queues: HashMap<&str, Vec<&Candidate>> = HashMap::new();
    for one in candidates {
        let may_leave = one.stays.is_none() && !one.user_ids.is_empty();
        if may_leave && !targets.contains(one.clan_id.as_str()) {
            queues.entry(&one.clan_id).or_default().push(one);
        }
    }
    for queue in queues.values_mut() {
        queue.sort_by(|a, b| leaves_before(mode, seed, a, b));
        queue.reverse();
    }

    let size_of = |sizes: &HashMap<String, usize>, id: &str| sizes.get(id).copied().unwrap_or(0);
    loop {
        let by_size = |a: &&str, b: &&str| {
            let (first, second) = (size_of(&sizes, a), size_of(&sizes, b));
            first.cmp(&second).then_with(|| Ord::cmp(*a, *b))
        };
        let target = targets.iter().copied().min_by(by_size);
        let source = queues.keys().copied().max_by(by_size);
        let (Some(target), Some(source)) = (target, source) else {
            break;
        };
        let (filled, given) = (size_of(&sizes, target), size_of(&sizes, source));
        if filled >= target_size {
            break;
        }
        let Some(one) = queues.get_mut(source).and_then(Vec::pop) else {
            queues.remove(source);
            continue;
        };
        let accounts = one.user_ids.len();
        if given < filled + 2 * accounts {
            // The largest clan can't give one more member: none can. Several
            // accounts may be too many where a single one still fits.
            if accounts == 1 {
                break;
            }
            continue;
        }
        sizes.insert(source.to_string(), given - accounts);
        sizes.insert(target.to_string(), filled + accounts);
        moves.push(Move {
            key: one.key.clone(),
            to_clan_id: target.to_string(),
        });
    }
    Plan { moves, sizes }
}
