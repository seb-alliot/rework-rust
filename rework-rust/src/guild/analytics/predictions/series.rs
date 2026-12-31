//! What a series of days becomes over the next ones, and those of the last
//! week that stand out.
use runique::prelude::*;

use super::{
    FEWEST_DAYS,
    trend_lines::{Fit, Observation, usual_gap, week_shape},
    weekday_of,
};
use crate::reading::periods::{key, moved};
use base_writing::format::rounded;

const DAYS_AHEAD: i32 = 7;
/// Below, nothing tells an odd day from a usual one.
const FEWEST_TO_COMPARE: usize = 10;
/// How far from the trend, in usual gaps, a day is told odd.
const ODD: f64 = 3.5;
/// How far it is left out of the trend itself.
const LEFT_OUT: f64 = 3.0;
/// Past this, the day is alarming.
const ALARMING: f64 = 6.0;
/// The days ahead fall between both bounds four times out of five.
const BOUNDS: f64 = 1.2816;

/// A day out of line with the others.
struct Odd {
    date: runique::chrono::NaiveDate,
    value: f64,
    expected: f64,
}

/// A day of a curve. What tells a day to come is left out of a day seen.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Point {
    date_key: String,
    value: f64,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    ahead: Option<Ahead>,
}

/// Between what bounds a day to come should fall.
#[derive(Serialize)]
struct Ahead {
    predicted: bool,
    lower: f64,
    upper: f64,
}

#[derive(Serialize)]
struct ExpectedRange {
    min: f64,
    max: f64,
}

pub(super) struct Projection {
    /// The days seen, then those to come.
    pub points: Vec<Point>,
    pub fit: Fit,
    odd: Vec<Odd>,
    gap: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Alert {
    #[serde(rename = "type")]
    kind: &'static str,
    metric: &'static str,
    message: String,
    severity: &'static str,
    date_key: String,
    value: f64,
    expected_range: ExpectedRange,
    /// In usual gaps.
    pub deviation: f64,
}

impl Projection {
    /// What is made every day, such as messages: it follows the week.
    pub fn of_flow(days: &[Observation]) -> Self {
        Self::of(days, true)
    }

    /// What adds up, such as members: no day of the week takes some away.
    pub fn of_level(days: &[Observation]) -> Self {
        Self::of(days, false)
    }

    fn of(days: &[Observation], follows_week: bool) -> Self {
        let mut points: Vec<_> = days
            .iter()
            .map(|day| Point {
                date_key: key(day.date),
                value: day.y,
                ahead: None,
            })
            .collect();
        let Some(last) = days.last().filter(|_| days.len() >= FEWEST_DAYS) else {
            return Self {
                points,
                fit: Fit::default(),
                odd: Vec::new(),
                gap: 0.0,
            };
        };

        // A first line that a raid doesn't bend finds the days to leave out
        // of the one published.
        let robust = Fit::robust(days);
        let gaps: Vec<f64> = days.iter().map(|day| day.y - robust.at(day.x)).collect();
        let usual = usual_gap(&gaps, days);
        let mut kept: Vec<Observation> = days
            .iter()
            .zip(&gaps)
            .filter(|(_, gap)| gap.abs() / usual <= LEFT_OUT)
            .map(|(day, _)| *day)
            .collect();
        if kept.len() < FEWEST_DAYS {
            kept = days.to_vec();
        }

        let fit = Fit::weighted(&kept);
        let week = if follows_week {
            week_shape(&kept, &fit)
        } else {
            [1.0; 7]
        };
        let expected = |x: f64, date| fit.at(x) * week[weekday_of(date)];
        let gaps: Vec<f64> = kept
            .iter()
            .map(|day| day.y - expected(day.x, day.date))
            .collect();
        let gap = usual_gap(&gaps, &kept);

        let odd = if days.len() >= FEWEST_TO_COMPARE {
            days[days.len() - 7..]
                .iter()
                .map(|day| Odd {
                    date: day.date,
                    value: day.y,
                    expected: expected(day.x, day.date),
                })
                .filter(|day| (day.value - day.expected).abs() / gap > ODD)
                .collect()
        } else {
            Vec::new()
        };

        points.extend((1..=DAYS_AHEAD).map(|ahead| {
            let date = moved(last.date, i64::from(ahead));
            let value = expected(last.x + f64::from(ahead), date);
            // The further, the less sure.
            let margin = BOUNDS * gap * f64::from(ahead).sqrt();
            Point {
                date_key: key(date),
                value: rounded(value).max(0.0),
                ahead: Some(Ahead {
                    predicted: true,
                    lower: rounded(value - margin).max(0.0),
                    upper: rounded(value + margin).max(0.0),
                }),
            }
        }));
        Self {
            points,
            fit,
            odd,
            gap,
        }
    }

    /// The odd days, told about `metric`, which the messages call `label`.
    pub fn alerts(&self, metric: &'static str, label: &str) -> Vec<Alert> {
        self.odd
            .iter()
            .map(|day| {
                let deviation = (day.value - day.expected).abs() / self.gap;
                let date_key = key(day.date);
                let (value, expected) = (rounded(day.value), rounded(day.expected));
                let (kind, what) = if day.value > day.expected {
                    ("spike", "Pic anormal")
                } else {
                    ("drop", "Chute anormale")
                };
                Alert {
                    kind,
                    metric,
                    message: format!(
                        "{what} de {label} le {date_key} ({value} pour {expected} attendus)"
                    ),
                    severity: if deviation > ALARMING {
                        "danger"
                    } else {
                        "warning"
                    },
                    date_key,
                    value,
                    expected_range: ExpectedRange {
                        min: rounded(day.expected - ODD * self.gap).max(0.0),
                        max: rounded(day.expected + ODD * self.gap),
                    },
                    deviation: rounded(deviation * 10.0) / 10.0,
                }
            })
            .collect()
    }
}
