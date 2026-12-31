//! The climb of the day: the same floors, the same mood and the same curse for
//! a whole server until midnight.
use runique::prelude::NaiveDate;

use crate::tower::choices::{Heat, Mood};

/// The shards of the three best climbs, given the day after.
pub const PODIUM: [i32; 3] = [60, 40, 25];

/// The number of the day (FNV-1a), day written `2026-09-28`.
pub fn seed_of(guild_id: &str, day: &str) -> i32 {
    let text = format!("{guild_id}:{day}");
    // The bot reads the first UTF-16 unit of each character: they are all one
    // unit long here.
    let hash = text.chars().fold(0x811c_9dc5_u32, |hash, letter| {
        (hash ^ u32::from(letter)).wrapping_mul(0x0100_0193)
    });
    hash.cast_signed()
}

/// The mood of every floor and the curse of the day.
pub fn challenge(guild_id: &str, day: &str) -> (Mood, Heat) {
    let seed = seed_of(guild_id, &format!("défi:{day}")).cast_unsigned();
    let moods: [Mood; 6] = [
        Mood::Flooded,
        Mood::Burning,
        Mood::Blessed,
        Mood::Mist,
        Mood::Frost,
        Mood::Moonless,
    ];
    let place = |number: u32, count: usize| usize::try_from(number).map_or(0, |n| n % count);
    (
        moods[place(seed, 6)],
        Heat::ALL[place(seed / 6, Heat::ALL.len())],
    )
}

/// The days played in a row once the climb of `day` is played.
pub fn next_streak(streak: i32, last: Option<NaiveDate>, day: NaiveDate) -> i32 {
    match last {
        Some(last) if last == day => Ord::max(1, streak),
        Some(last) if last.succ_opt() == Some(day) => Ord::max(0, streak) + 1,
        _ => 1,
    }
}

/// The share of shards a streak adds: nothing the first day, then 5 % a day.
pub fn streak_bonus(streak: i32) -> f64 {
    (f64::from(Ord::max(0, streak - 1)) * 0.05).min(0.25)
}
