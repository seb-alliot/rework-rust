//! The score of a day, and what moved it.
use runique::prelude::*;

use super::{WHOLE, day_of};
use crate::{
    answer::{Point, Pulse, Scores, Snapshot},
    reasons::{Advice, DIMENSIONS},
};
use pages_core::dashboard::shared::{
    figures::measures::Score,
    writing::translated_texts::{change_in, decimal, number, text, text_with},
};

/// Under it, a factor explains nothing.
pub(super) const LEAST_IMPACT: f64 = 0.5;

pub(super) const MOST_REASONS: usize = 4;

#[derive(Serialize)]
pub(super) struct DayScore {
    score: Score,
    aria: String,
    verdict: String,
    trend: String,
    trend_icon: &'static str,
    trend_tone: &'static str,
    date: String,
    confidence: Option<String>,
    rank: Option<Rank>,
    today: Option<Score>,
}

/// Among the servers of the same size.
#[derive(Serialize)]
struct Rank {
    text: String,
    hint: String,
    percent: f64,
}

/// The last days, the last full one included.
pub fn points_of(pulse: &Pulse) -> Vec<Point> {
    let current = &pulse.current;
    let mut points: Vec<Point> = pulse
        .history
        .iter()
        .filter(|point| point.date_key != current.date_key)
        .map(Point::copied)
        .collect();
    // An older day than the history's last one isn't added to its end.
    let is_last = points
        .last()
        .is_none_or(|last| last.date_key < current.date_key);
    if !is_last {
        return pulse.history.iter().map(Point::copied).collect();
    }
    points.push(Point {
        date_key: current.date_key.clone(),
        scores: current.scores,
        metrics: pulse.metrics,
        alerts: Some(current.alerts.clone()),
    });
    points
}

impl DayScore {
    pub(super) fn of(pulse: &Pulse) -> Self {
        let Snapshot {
            date_key,
            scores,
            trend,
            trend_delta,
            confidence,
            ..
        } = &pulse.current;
        let score = Score::of(scores.score.round() as i64);
        let (trend_icon, trend_tone) = match trend.as_str() {
            "UP" => ("trending-up", "success"),
            "DOWN" => ("trending-down", "danger"),
            _ => ("minus", "neutral"),
        };
        Self {
            aria: text_with("pulse_score_aria", &[("score", &score.value.to_string())]),
            verdict: text(match score.value {
                80.. => "pulse_score_excellent",
                60.. => "pulse_score_good",
                40.. => "pulse_score_average",
                20.. => "pulse_score_weak",
                _ => "pulse_score_critical",
            }),
            score,
            trend: if *trend_delta == 0.0 {
                text("pulse_stable")
            } else {
                let delta = change_in(*trend_delta, "anx_unit_points", "value");
                text_with("pulse_trend_vs_week", &[("delta", &delta)])
            },
            trend_icon,
            trend_tone,
            date: day_of(date_key),
            confidence: confidence.map(|confidence| {
                text(if confidence >= 70.0 {
                    "pulse_confidence_high"
                } else if confidence >= 40.0 {
                    "pulse_confidence_medium"
                } else {
                    "pulse_confidence_low_label"
                })
            }),
            rank: pulse.benchmark.as_ref().map(|rank| Rank {
                text: text_with(
                    "pulse_benchmark",
                    &[
                        ("pct", &decimal(rank.percentile, 0)),
                        ("min", &number(rank.min_members)),
                        ("max", &number(rank.max_members)),
                    ],
                ),
                hint: text_with("pulse_benchmark_hint", &[("peers", &number(rank.peers))]),
                percent: rank.percentile.clamp(0.0, 100.0),
            }),
            today: pulse
                .today
                .as_ref()
                .map(|today| Score::of(today.scores.score.round() as i64)),
        }
    }
}

/// When the server may be bumped again.
pub(super) fn bump_of(pulse: &Pulse) -> Option<Advice> {
    let bump = pulse.bump_status.as_ref()?;
    let provider = ("provider", bump.provider_label.as_str());
    let minutes = (bump.next_bump_at - Utc::now()).num_minutes().max(0);
    Some(Advice {
        level: if bump.overdue { "success" } else { "info" },
        text: if bump.overdue {
            text_with("pulse_bump_available", &[provider])
        } else {
            text_with(
                "pulse_bump_next_in",
                &[provider, ("minutes", &number(minutes))],
            )
        },
        href: None,
    })
}

/// The score, then its parts: what the history shows one at a time.
pub(super) struct Measure {
    pub(super) id: &'static str,
    pub(super) label: String,
    pub(super) color: &'static str,
    pub(super) of: fn(&Scores) -> f64,
}

pub(super) fn measures() -> Vec<Measure> {
    let whole = Measure {
        id: WHOLE,
        label: text("pulse_series_score"),
        color: "var(--series-1)",
        of: |scores| scores.score,
    };
    std::iter::once(whole)
        .chain(DIMENSIONS.iter().map(|dimension| Measure {
            id: dimension.id,
            label: text(dimension.label),
            color: dimension.color,
            of: dimension.of,
        }))
        .collect()
}
