//! How a character grows.

/// What each level adds by itself: most of the growth comes from the points to
/// spend, which make each character different.
pub const STAT_PER_LEVEL: i32 = 1;
pub const HEALTH_PER_LEVEL: i32 = 8;
pub const SKILL_POINTS_PER_LEVEL: i32 = 1;

/// At once, against an endless loop on a damaged row.
const MOST_LEVELS: i32 = 100;

/// The experience that leads from `level` to the next one.
pub const fn xp_after(level: i32) -> i32 {
    level.saturating_mul(100)
}

/// The levels gained at once, and the experience they take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Growth {
    pub levels: i32,
    pub xp: i32,
}

/// What a character of this level gains with its experience.
pub fn growth(level: i32, xp: i32) -> Option<Growth> {
    let mut grown = Growth { levels: 0, xp: 0 };
    while grown.levels < MOST_LEVELS && xp - grown.xp >= xp_after(level + grown.levels) {
        grown.xp += xp_after(level + grown.levels);
        grown.levels += 1;
    }
    (grown.levels > 0).then_some(grown)
}
