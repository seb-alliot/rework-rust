//! What the people met in the Tower ask for, and what they give, in the gold of
//! the climb.
use crate::{
    chance::{SeededRng, js_numbers::rounded},
    tower::choices::FoeRank,
};

fn by_level(plain: i32, level: i32, each: i32) -> f64 {
    f64::from(plain) + f64::from(Ord::max(1, level)) * f64::from(each)
}

pub fn blacksmith(level: i32) -> f64 {
    by_level(20, level, 3)
}

pub fn mercenary(level: i32) -> f64 {
    by_level(30, level, 4)
}

pub fn mentor(level: i32) -> f64 {
    by_level(40, level, 5)
}

pub fn oracle(level: i32) -> f64 {
    by_level(25, level, 3)
}

/// What drinking takes from the fountain of the server.
pub fn fountain_drink(level: i32) -> f64 {
    by_level(20, level, 2)
}

pub fn fountain_gift(level: i32) -> f64 {
    by_level(10, level, 1)
}

/// The gold of a piece left behind.
pub fn scrap(level: i32) -> f64 {
    3.0 + f64::from(level)
}

fn spread(luck: &mut SeededRng) -> f64 {
    0.85 + luck.draw() * 0.3
}

/// The gold a beaten creature leaves.
pub fn fight_gold(level: i32, rank: FoeRank, more: f64, luck: &mut SeededRng) -> f64 {
    let plain = (6.0 + f64::from(level) * 2.0) * rank.gold();
    rounded(plain * spread(luck) * (1.0 + more))
}

pub fn chest_gold(level: i32, luck: &mut SeededRng) -> f64 {
    rounded((10.0 + f64::from(level) * 3.0) * spread(luck))
}
