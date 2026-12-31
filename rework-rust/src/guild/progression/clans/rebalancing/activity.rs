//! How active a member is, by the days they were there: raw totals would make
//! those who came late in the season leave first.
use runique::prelude::{NaiveDateTime, Serialize};

const DAY: f64 = 24.0 * 60.0 * 60.0 * 1000.0;
/// The least presence for the points of the last season to judge a member: a few
/// points in two days say nothing.
const LEAST_DAYS: f64 = 7.0;

/// Which season the measure comes from.
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Basis {
    Previous,
    Current,
    /// There since less than a day: nothing is known yet.
    None,
}

#[derive(Clone, Copy)]
pub struct Window {
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
}

#[derive(Clone, Copy)]
pub struct Activity {
    pub basis: Basis,
    pub points: i64,
    pub days: f64,
    /// Points for each day there: what tells the members apart.
    pub rate: f64,
}

fn days_between(start: NaiveDateTime, end: NaiveDateTime) -> f64 {
    (end - start).num_milliseconds() as f64 / DAY
}

impl Window {
    fn days_of(&self, joined_at: Option<NaiveDateTime>) -> f64 {
        let from = joined_at.map_or(self.start, |joined_at| Ord::max(joined_at, self.start));
        days_between(from, self.end).max(0.0)
    }
}

/// `previous` and `current`: the seasons, and the points the member made in each.
/// Without a known arrival, they were always there.
pub fn measure(
    joined_at: Option<NaiveDateTime>,
    previous: Option<(Window, i64)>,
    (current, points): (Window, i64),
) -> Activity {
    let judged = |basis, points: i64, days: f64| {
        let points = Ord::max(0, points);
        Activity {
            basis,
            points,
            days,
            rate: if basis == Basis::None {
                0.0
            } else {
                points as f64 / days
            },
        }
    };
    if let Some((window, points)) = previous {
        // A shorter season would judge nobody.
        let least = LEAST_DAYS.min(days_between(window.start, window.end) / 2.0);
        let days = window.days_of(joined_at);
        if days > 0.0 && days >= least {
            return judged(Basis::Previous, points, days);
        }
    }
    let days = current.days_of(joined_at);
    let basis = if days >= 1.0 {
        Basis::Current
    } else {
        Basis::None
    };
    judged(basis, points, days)
}
