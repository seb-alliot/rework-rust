//! What the parts of the score are made of, and how a value becomes a score.
use runique::prelude::*;

use super::{
    NOTHING_TO_JUDGE,
    measured_day::{Habit, Measures},
};
use base_writing::format::rounded;

/// The five parts of the score, in the order of the page.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Dimension {
    Activity,
    Engagement,
    Growth,
    Moderation,
    Health,
}

impl Dimension {
    /// What the part weighs in the score; the five make 1.
    pub(super) fn weight(self) -> f64 {
        match self {
            Self::Activity | Self::Engagement => 0.25,
            Self::Growth => 0.2,
            Self::Moderation | Self::Health => 0.15,
        }
    }

    /// The part on a server without anyone.
    pub(super) fn of_nobody(self) -> f64 {
        match self {
            Self::Activity | Self::Engagement => 0.0,
            Self::Growth => 50.0,
            Self::Moderation | Self::Health => NOTHING_TO_JUDGE,
        }
    }
}

/// Something measured, why the score is what it is.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Factor {
    pub(super) key: &'static str,
    pub(super) dimension: Dimension,
    /// From 0 to 100.
    pub(super) score: f64,
    /// Its share of the part.
    pub(super) weight: f64,
    /// The points it gives to the whole score, or takes, against a 50.
    pub(super) impact: f64,
    pub(super) value: f64,
    /// What is usual, on the scale of `value`.
    pub(super) reference: Option<f64>,
    /// `server`: the habit of this one; `typical`: a mark for its size.
    pub(super) reference_kind: &'static str,
}

/// From 0 up to nearly 100, 50 for `half`: no step anywhere.
pub(super) fn rising(value: f64, half: f64) -> f64 {
    if value > 0.0 && half > 0.0 {
        100.0 * value / (value + half)
    } else {
        0.0
    }
}

/// The same from 100 down, for what is better small.
pub(super) fn falling(value: f64, half: f64) -> f64 {
    if value <= 0.0 {
        100.0
    } else if half <= 0.0 {
        0.0
    } else {
        100.0 * half / (value + half)
    }
}

/// The larger a server, the smaller the share of it that shows up.
pub(super) fn size_factor(humans: f64) -> f64 {
    if humans > 0.0 {
        (humans / 100.0).powf(-0.3).clamp(0.35, 2.5)
    } else {
        1.0
    }
}

pub(super) fn whole_score(score: f64) -> i32 {
    if score.is_finite() {
        rounded(score).clamp(0.0, 100.0) as i32
    } else {
        0
    }
}

/// Something measured, before the part shares its weights out.
pub(super) struct Raw {
    pub(super) key: &'static str,
    pub(super) weight: f64,
    pub(super) value: f64,
    pub(super) score: f64,
    pub(super) reference: Option<f64>,
    pub(super) reference_kind: &'static str,
}

impl Raw {
    /// Against a mark every server has.
    pub(super) fn typical(
        key: &'static str,
        weight: f64,
        value: f64,
        score: f64,
        mark: Option<f64>,
    ) -> Self {
        Self {
            key,
            weight,
            value,
            score,
            reference: mark,
            reference_kind: "typical",
        }
    }

    /// Against the mark `usual`, and more and more against the habit of the
    /// server as its days add up, up to half.
    pub(super) fn against_habit(
        key: &'static str,
        weight: f64,
        value: f64,
        usual: f64,
        measures: &Measures,
        pick: fn(&Habit) -> f64,
    ) -> Self {
        let absolute = rising(value, usual);
        let share = measures
            .habit
            .filter(|habit| habit.days >= 7)
            .map_or(0.0, |habit| {
                (0.5 * ((habit.days as f64 - 6.0) / 14.0)).min(0.5)
            });
        // A Tuesday is judged against Tuesdays, once there are enough.
        let habit = measures
            .weekday_habit
            .filter(|habit| habit.days >= 3)
            .or(measures.habit)
            .map_or(0.0, |habit| pick(&habit));
        if share <= 0.0 || habit <= 0.0 {
            return Self::typical(key, weight, value, absolute, Some(usual));
        }
        let relative = rising(value / habit, 0.7);
        Self {
            key,
            weight,
            value,
            score: absolute * (1.0 - share) + relative * share,
            reference: Some(habit),
            reference_kind: "server",
        }
    }
}
