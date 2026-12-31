//! What a bet allows, worked out without the database: `packages/shared/src/clans/bets.ts`.
use base_writing::sent_values::cut_text;

pub const LONGEST_SUBJECT: usize = 200;
const LONGEST_LABEL: usize = 60;
pub const FEWEST_PLACES: i64 = 2;
const FEWEST_SIDES: usize = 2;
/// The stake is one of a side, shared between its places.
pub const BY_SIDE: &str = "PER_SIDE";

/// A side of a bet about to be opened.
pub struct SideSpec {
    pub label: String,
    /// Without one, it fills up without end.
    pub capacity: Option<i32>,
}

impl SideSpec {
    pub fn new(label: &str, capacity: Option<i32>) -> Self {
        Self {
            label: cut_text(label, LONGEST_LABEL).to_string(),
            capacity,
        }
    }
}

/// Why the sides typed can't be taken.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BadSides {
    TooFew,
    TooMany,
    SameName,
    NoCapacity,
    TooManyPlaces,
    Unreadable,
}

/// The subject on one line: it goes in a title and in the name of a thread.
pub fn subject_of(typed: &str) -> String {
    typed.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A side written `Rouge:3`: its name, and its places when they are said.
fn side_written(part: &str) -> (&str, Option<&str>) {
    match part.rsplit_once(':') {
        Some((label, places))
            if !places.is_empty() && places.chars().all(|digit| digit.is_ascii_digit()) =>
        {
            (label, Some(places))
        }
        _ => (part, None),
    }
}

/// Reads the sides typed on one line: `Rouge:1, Bleu:3`. A stake set by side needs the
/// places of each: the share of its members would otherwise change at each arrival, after
/// the others paid.
pub fn sides_of(
    typed: &str,
    most_sides: i32,
    most_places: i32,
    stake_mode: &str,
) -> Result<Vec<SideSpec>, BadSides> {
    let parts: Vec<&str> = typed
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < FEWEST_SIDES {
        return Err(BadSides::TooFew);
    }
    if i32::try_from(parts.len()).is_ok_and(|count| count > most_sides) {
        return Err(BadSides::TooMany);
    }
    let mut sides: Vec<SideSpec> = Vec::new();
    for part in parts {
        let (label, places) = side_written(part);
        let capacity = match places {
            Some(places) => Some(
                places
                    .parse::<i32>()
                    .ok()
                    .filter(|places| *places >= 1)
                    .ok_or(BadSides::Unreadable)?,
            ),
            None => None,
        };
        let side = SideSpec::new(label.trim(), capacity);
        if side.label.is_empty() {
            return Err(BadSides::Unreadable);
        }
        let name = side.label.to_lowercase();
        if sides.iter().any(|known| known.label.to_lowercase() == name) {
            return Err(BadSides::SameName);
        }
        if side.capacity.is_none() && stake_mode == BY_SIDE {
            return Err(BadSides::NoCapacity);
        }
        sides.push(side);
    }
    let places = sides
        .iter()
        .map(|side| i64::from(side.capacity.unwrap_or(1)));
    if Iterator::sum::<i64>(places) > i64::from(most_places) {
        return Err(BadSides::TooManyPlaces);
    }
    Ok(sides)
}

/// What the next one to take a place puts in. A stake set by side is shared between the
/// places still to pay, so that who leaves gives their share back to who comes: `paid` is
/// what each one there put in.
pub fn next_stake(stake: i32, stake_mode: &str, capacity: Option<i32>, paid: &[i32]) -> i64 {
    let stake = Ord::max(0, i64::from(stake));
    if stake_mode != BY_SIDE {
        return stake;
    }
    let taken = i64::try_from(paid.len()).unwrap_or(i64::MAX);
    let places = i64::from(Ord::max(1, capacity.unwrap_or(1))) - taken;
    let paid = paid.iter().map(|stake| i64::from(Ord::max(0, *stake)));
    let left = stake - Iterator::sum::<i64>(paid);
    if places <= 0 || left <= 0 {
        return 0;
    }
    // Rounded up: the last place settles the exact count.
    (left + places - 1) / places
}

/// What a stake is made of: the points the member has, the rest on credit.
#[derive(Clone, Copy)]
pub struct Funding {
    pub points: i64,
    pub credit: i64,
}

pub enum NotFunded {
    TooFewPoints,
    TooMuchOwed,
}

/// The points go first: a member would otherwise keep a score made of points already
/// engaged elsewhere. `most_owed` is `None` where nobody bets on credit.
pub fn funded(
    stake: i64,
    points: i64,
    owed: i64,
    most_owed: Option<i64>,
) -> Result<Funding, NotFunded> {
    let points = Ord::max(0, points);
    if stake <= points {
        return Ok(Funding {
            points: stake,
            credit: 0,
        });
    }
    let most_owed = most_owed.ok_or(NotFunded::TooFewPoints)?;
    let credit = stake - points;
    if Ord::max(0, owed) + credit > most_owed {
        return Err(NotFunded::TooMuchOwed);
    }
    Ok(Funding { points, credit })
}

/// Shares `pot` between those who won by what each put in, given in the order they came.
/// What doesn't divide goes to the first ones: exactly the pot is paid.
pub fn shares(pot: i64, engaged: &[i64]) -> Vec<i64> {
    let pot = Ord::max(0, pot);
    let count = i64::try_from(engaged.len()).unwrap_or(i64::MAX);
    if count == 0 {
        return Vec::new();
    }
    let total = Iterator::sum::<i64>(engaged.iter());
    let mut shares: Vec<i64> = engaged
        .iter()
        .map(|engaged| {
            if total > 0 {
                let share = i128::from(pot) * i128::from(*engaged) / i128::from(total);
                i64::try_from(share).unwrap_or(0)
            } else {
                pot / count
            }
        })
        .collect();
    let left = pot - Iterator::sum::<i64>(shares.iter());
    for share in shares
        .iter_mut()
        .take(usize::try_from(left).unwrap_or(usize::MAX))
    {
        *share += 1;
    }
    shares
}
