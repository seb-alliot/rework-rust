//! The rating of the players, without a database.
use guild_rpg::chance::js_numbers::rounded_i32;

/// Where everybody starts.
pub const START: i32 = 1_000;
/// Losing never locks anybody below it.
const FLOOR: i32 = 100;
/// How far apart two opponents offered to each other may be.
const WINDOW: u32 = 250;
/// High, for the ladder of a server to sort itself in a few duels.
const MOST_EXCHANGED: f64 = 32.0;

/// Only for show, but it is what they aim at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tier {
    pub name: &'static str,
    pub emoji: &'static str,
}

impl Tier {
    pub const fn of(rating: i32) -> Self {
        let (name, emoji) = match rating {
            1_600.. => ("Champion", "👑"),
            1_400.. => ("Maître", "💎"),
            1_200.. => ("Vétéran", "🥇"),
            1_000.. => ("Combattant", "🥈"),
            800.. => ("Recrue", "🥉"),
            _ => ("Bleu", "🪵"),
        };
        Self { name, emoji }
    }
}

/// The points a duel moves, at least one: beating someone stronger gives more.
pub(super) fn exchanged(winner: i32, loser: i32) -> i32 {
    let gap = f64::from(loser) - f64::from(winner);
    let expected = 1.0 / (1.0 + 10_f64.powf(gap / 400.0));
    Ord::max(1, rounded_i32(MOST_EXCHANGED * (1.0 - expected)))
}

pub(super) fn moved(rating: i32, points: i32, is_won: bool) -> i32 {
    let change = if is_won { points } else { -points };
    Ord::max(FLOOR, rating + change)
}

/// Above zero for victories in a row, under it for defeats.
pub(super) fn next_streak(streak: i32, is_won: bool) -> i32 {
    if is_won {
        Ord::max(0, streak) + 1
    } else {
        Ord::min(0, streak) - 1
    }
}

/// The coins and the experience of who asked for the duel. They follow the points and not the
/// level, or the strong ones would farm the beginners.
pub(super) fn reward(points: i32, is_won: bool) -> (i64, i64) {
    if is_won {
        let points = i64::from(points);
        (40 + points * 6, 15 + points * 2)
    } else {
        (0, 5)
    }
}

/// Somebody to challenge.
#[derive(Clone, Debug)]
pub struct Opponent {
    pub user_id: String,
    pub level: i32,
    pub rating: i32,
}

/// Those near `rating`, the closest first; everybody when nobody is.
pub(super) fn matched(rating: i32, mut others: Vec<Opponent>) -> Vec<Opponent> {
    let gap = |other: &Opponent| other.rating.abs_diff(rating);
    if others.iter().any(|other| gap(other) <= WINDOW) {
        others.retain(|other| gap(other) <= WINDOW);
    }
    others.sort_by_key(gap);
    others
}
