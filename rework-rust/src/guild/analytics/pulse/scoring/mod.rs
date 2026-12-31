//! How a day of a server is scored: five parts, each the average of what
//! could be measured. What doesn't exist (no ticket, no voice) isn't scored,
//! and the weights left are shared out again.
//!
//! As the bot's `pulseScoring.ts`, which scores every server at night with
//! the same marks: both must change together, with `MODEL_VERSION`.
mod factors;
mod measured_day;
mod parts;

use runique::prelude::*;

use crate::median;
use base_writing::format::rounded;
use factors::{Dimension, Raw, whole_score};
use parts::{activity, engagement, growth, health, moderation};

pub(super) use factors::Factor;
pub(super) use measured_day::{Day, Habit, Measures, Week};
pub(super) use parts::{FEWEST_QUESTIONS, TOXICITY};

pub const MODEL_VERSION: i32 = 2;

/// From 0 to 100.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Scores {
    pub score: i32,
    pub activity_score: i32,
    pub moderation_score: i32,
    pub growth_score: i32,
    pub engagement_score: i32,
    pub health_score: i32,
}

pub(super) struct Verdict {
    pub scores: Scores,
    pub factors: Vec<Factor>,
    /// How sure it is, out of 100.
    pub confidence: i32,
}

/// A part where nothing could be measured: neither blamed nor praised.
const NOTHING_TO_JUDGE: f64 = 75.0;

const EVERY_FACTOR: f64 = 14.0;

/// The part made of `found`; `nothing` when it is empty.
fn combined(dimension: Dimension, found: Vec<Raw>, nothing: f64) -> (f64, Vec<Factor>) {
    let whole: f64 = found.iter().map(|raw| raw.weight).sum();
    if whole <= 0.0 {
        return (nothing, Vec::new());
    }
    let mut score = 0.0;
    let factors = found
        .into_iter()
        .map(|raw| {
            let weight = raw.weight / whole;
            let exact = if raw.score.is_finite() {
                raw.score.clamp(0.0, 100.0)
            } else {
                0.0
            };
            score += rounded(exact) * weight;
            let impact = (exact - 50.0) * weight * dimension.weight();
            Factor {
                key: raw.key,
                dimension,
                score: rounded(exact),
                weight: rounded(weight * 1000.0) / 1000.0,
                impact: rounded(impact * 10.0) / 10.0,
                value: raw.value,
                reference: raw.reference,
                reference_kind: raw.reference_kind,
            }
        })
        .collect();
    (score, factors)
}

pub(super) fn give_verdict(measures: &Measures) -> Verdict {
    use Dimension::{Activity, Engagement, Growth, Health, Moderation};

    let part = |dimension: Dimension| {
        if measures.day.humans <= 0.0 {
            return (dimension.of_nobody(), Vec::new());
        }
        match dimension {
            Activity => combined(dimension, activity(measures), 0.0),
            Engagement => combined(dimension, engagement(measures), 0.0),
            Growth => combined(dimension, growth(measures), 50.0),
            Moderation => combined(dimension, moderation(measures), NOTHING_TO_JUDGE),
            Health => combined(dimension, health(measures), NOTHING_TO_JUDGE),
        }
    };
    let mut score = 0.0;
    let mut factors = Vec::new();
    let [activity, engagement, growth, moderation, health] =
        [Activity, Engagement, Growth, Moderation, Health].map(|dimension| {
            let (of_part, its_factors) = part(dimension);
            score += of_part * dimension.weight();
            factors.extend(its_factors);
            whole_score(of_part)
        });
    Verdict {
        scores: Scores {
            score: whole_score(score),
            activity_score: activity,
            moderation_score: moderation,
            growth_score: growth,
            engagement_score: engagement,
            health_score: health,
        },
        confidence: confidence(measures, factors.len()),
        factors,
    }
}

/// Four members and no past don't tell as much as three hundred and a month.
fn confidence(measures: &Measures, factors: usize) -> i32 {
    let humans = measures.day.humans;
    if humans <= 0.0 {
        return 0;
    }
    let volume = (f64::from(measures.day.active) / 25.0).min(1.0);
    let days = measures.habit.map_or(0, |habit| habit.days);
    let past = (days as f64 / 21.0).min(1.0);
    let size = (humans / 50.0).min(1.0);
    let covered = (factors as f64 / (EVERY_FACTOR * 0.6)).min(1.0);
    whole_score(100.0 * (0.4 * volume + 0.3 * past + 0.15 * size + 0.15 * covered))
}

/// Whether the day is above or below the usual score, the middle one of the
/// `previous` days, and by how much.
pub(super) fn trend(score: i32, previous: &[i32]) -> (&'static str, i32) {
    /// Below, nothing really moved.
    const STEADY: i32 = 3;

    let previous = previous.iter().take(7).copied().map(f64::from).collect();
    let Some(usual) = median(previous) else {
        return ("STABLE", 0);
    };
    let moved = rounded(f64::from(score) - usual) as i32;
    let trend = if moved > STEADY {
        "UP"
    } else if moved < -STEADY {
        "DOWN"
    } else {
        "STABLE"
    };
    (trend, moved)
}
