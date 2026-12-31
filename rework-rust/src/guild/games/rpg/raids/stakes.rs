//! How much health a team has to bring down, and what it earns for it.
use crate::chance::js_numbers::rounded;

/// The health of a raid, as its row keeps it.
#[derive(Clone, Copy, Debug)]
pub struct RaidHealth {
    pub per_member: i32,
    /// Keeps the boss of a tiny team from being trivial.
    pub floor: i32,
    /// Keeps the one of a crowd within reach.
    pub cap: i32,
}

/// Beyond, the part of a member would no longer fit in its column.
const MOST_ENVELOPE: f64 = 100_000_000.0;

impl RaidHealth {
    /// What a team of this size has to bring down.
    pub fn of_team(self, members: i32) -> i32 {
        let cap = Ord::max(self.floor, self.cap);
        let whole = Ord::max(1, members).saturating_mul(self.per_member);
        Ord::clamp(whole, self.floor, cap)
    }

    /// What a team shares, from the reward set for each member. It follows the
    /// health rather than the number of members: splitting up into tiny teams
    /// pays nothing more.
    pub fn envelope(self, reward_per_member: i32, members: i32) -> i32 {
        let reward = f64::from(Ord::max(0, reward_per_member));
        let whole = reward * f64::from(self.of_team(members)) / f64::from(self.per_member);
        rounded(whole).min(MOST_ENVELOPE) as i32
    }
}

/// Shares an envelope between those who struck: `equal_share` of it evenly,
/// the rest by the damage dealt. Everything by the damage would discourage the
/// low levels, everything evenly would pay one blow for form's sake.
pub fn shared_out<'a>(
    assaults: impl IntoIterator<Item = (&'a str, i32)>,
    envelope: i32,
    equal_share: f64,
) -> Vec<(&'a str, i32)> {
    let mut strikers: Vec<(&'a str, f64)> = Vec::new();
    for (user_id, damage) in assaults {
        let damage = f64::from(Ord::max(0, damage));
        match strikers.iter_mut().find(|(known, _)| *known == user_id) {
            Some((_, whole)) => *whole += damage,
            None => strikers.push((user_id, damage)),
        }
    }
    if strikers.is_empty() || envelope <= 0 {
        return Vec::new();
    }
    let envelope = f64::from(envelope);
    let count = f64::from(u32::try_from(strikers.len()).unwrap_or(u32::MAX));
    let whole_damage = strikers.iter().fold(0.0, |sum, (_, damage)| sum + damage);
    let even = (envelope * equal_share.clamp(0.0, 1.0) / count).floor();
    let pool = envelope - even * count;
    let part = |(user_id, damage): (&'a str, f64)| {
        let by_damage = if whole_damage > 0.0 {
            (pool * damage / whole_damage).floor()
        } else {
            0.0
        };
        (user_id, (even + by_damage) as i32)
    };
    strikers.into_iter().map(part).collect()
}
