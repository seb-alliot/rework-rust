//! The days in a row a member was active, and what they add to the points they earn
//! (`ranked/streaks.ts` of `@kotbo/shared`). A day is one in UTC.
use runique::prelude::NaiveDate;

use entities_progression::{ranked_config, ranked_member};

pub(super) struct Streak {
    pub days: i32,
    pub best: i32,
    pub last_active: String,
    /// The missed days the member can still make up for.
    pub freezes: i32,
}

impl Streak {
    /// The streak of `member` once they are active on the day `today`; `None` when that
    /// changes nothing, as after the first time of the day.
    pub fn moved_on(
        member: &ranked_member::Model,
        today: NaiveDate,
        grace_days: i32,
    ) -> Option<Self> {
        let days = Ord::max(0, member.streak_days);
        let best = Ord::max(0, member.best_streak);
        let freezes = Ord::max(0, member.streak_freezes);
        let today_key = day_key(today);
        if member.last_active_date.as_deref() == Some(today_key.as_str()) {
            return None;
        }
        let last_day = member.last_active_date.as_deref().and_then(day_of);
        let gap = last_day.map(|last_day| (today - last_day).num_days());
        let begun_again = |best| Self {
            days: 1,
            best: Ord::max(best, 1),
            last_active: today_key.clone(),
            freezes,
        };
        let Some(gap) = gap else {
            return Some(begun_again(best));
        };
        // A clock set back, or an old copy of the database: no day is given for it.
        if gap <= 0 {
            let days = Ord::max(days, 1);
            return Some(Self {
                days,
                best: Ord::max(best, days),
                last_active: member.last_active_date.clone().unwrap_or(today_key),
                freezes,
            });
        }
        let missed = i32::try_from(gap - 1).unwrap_or(i32::MAX);
        if missed > 0 && (missed > grace_days || missed > freezes) {
            return Some(begun_again(Ord::max(best, days)));
        }
        let days = days.saturating_add(1);
        Some(Self {
            days,
            best: Ord::max(best, days),
            last_active: today_key,
            freezes: freezes - missed,
        })
    }
}

/// What `days` in a row multiply the points by: more each day after the first, up to what
/// the server chose.
pub(super) fn multiplier(days: i32, settings: &ranked_config::Model) -> f64 {
    if !settings.streak_enabled || days <= 1 {
        return 1.0;
    }
    let by_day = f64::max(0.0, settings.streak_bonus_per_day);
    let most = f64::max(0.0, settings.streak_max_bonus);
    1.0 + f64::min(most, by_day * f64::from(days - 1))
}

/// A day as the lines of the members hold it.
pub(super) fn day_key(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

fn day_of(key: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()
}
