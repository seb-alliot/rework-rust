//! The lines drawn through the days of a server, and how far its days stray
//! from them.
use chrono::NaiveDate;

use super::weekday_of;
use crate::guild::analytics::median;

/// What a day held.
#[derive(Clone, Copy)]
pub(super) struct Observation {
    /// The days since the first one read: a day the bot missed leaves a gap.
    pub x: f64,
    pub y: f64,
    pub date: NaiveDate,
}

/// A straight line, and how well it tells the days it was drawn from.
#[derive(Default)]
pub(super) struct Fit {
    pub slope: f64,
    pub intercept: f64,
    /// From 0 to 1.
    pub r_squared: f64,
}

impl Fit {
    pub fn at(&self, x: f64) -> f64 {
        self.intercept + self.slope * x
    }

    /// Weighted least squares: the latest day weighs four times the first, so
    /// that the line follows a turn without forgetting the past.
    pub fn weighted(days: &[Observation]) -> Self {
        let (Some(first), Some(last)) = (days.first(), days.last()) else {
            return Self::default();
        };
        if days.len() == 1 {
            return Self::flat(first.y);
        }
        let span = if last.x == first.x {
            1.0
        } else {
            last.x - first.x
        };

        let [mut w, mut wx, mut wy, mut wxy, mut wxx] = [0.0; 5];
        for day in days {
            let weight = 0.25 + 0.75 * ((day.x - first.x) / span);
            w += weight;
            wx += weight * day.x;
            wy += weight * day.y;
            wxy += weight * day.x * day.y;
            wxx += weight * day.x * day.x;
        }
        let denominator = w * wxx - wx * wx;
        if !denominator.is_finite() || denominator.abs() < 1e-9 {
            return Self::flat(wy / w);
        }
        let slope = (w * wxy - wx * wy) / denominator;
        let line = Self {
            slope,
            intercept: (wy - slope * wx) / w,
            r_squared: 0.0,
        };

        let average = wy / w;
        let left_out: f64 = days
            .iter()
            .map(|day| (day.y - line.at(day.x)).powi(2))
            .sum();
        let spread: f64 = days.iter().map(|day| (day.y - average).powi(2)).sum();
        let told = if spread > 0.0 {
            1.0 - left_out / spread
        } else {
            0.0
        };
        // Adjusted: a line drawn from few days is easily a good one.
        let count = days.len() as f64;
        let told = if days.len() > 2 {
            1.0 - (1.0 - told) * ((count - 1.0) / (count - 2.0))
        } else {
            told
        };
        Self {
            r_squared: told.clamp(0.0, 1.0),
            ..line
        }
    }

    /// Theil–Sen: the middle slope between every pair of days. A third of them
    /// may be out of line without bending it, where least squares would call a
    /// raid usual and the days around it odd.
    pub fn robust(days: &[Observation]) -> Self {
        let slopes: Vec<f64> = days
            .iter()
            .enumerate()
            .flat_map(|(place, one)| days[place + 1..].iter().map(move |other| (one, other)))
            .filter(|(one, other)| one.x != other.x)
            .map(|(one, other)| (other.y - one.y) / (other.x - one.x))
            .collect();
        let Some(slope) = median(slopes) else {
            return Self::flat(days.first().map_or(0.0, |day| day.y));
        };
        let heights = days.iter().map(|day| day.y - slope * day.x).collect();
        Self {
            slope,
            intercept: median(heights).unwrap_or(0.0),
            r_squared: 0.0,
        }
    }

    fn flat(height: f64) -> Self {
        Self {
            intercept: height,
            ..Self::default()
        }
    }
}

/// How far `gaps` usually go. Never nothing: with most days alike, any other
/// would stray infinitely far.
pub(super) fn usual_gap(gaps: &[f64], days: &[Observation]) -> f64 {
    /// From a median gap to a standard deviation.
    const TO_DEVIATION: f64 = 1.0 / 0.6745;

    let middle = median(gaps.to_vec()).unwrap_or(0.0);
    let distances = gaps.iter().map(|gap| (gap - middle).abs()).collect();
    let deviation = median(distances).unwrap_or(0.0) * TO_DEVIATION;
    let height = median(days.iter().map(|day| day.y).collect()).unwrap_or(0.0);
    deviation.max(height.abs() * 0.02).max(0.5)
}

/// What each day of the week does to the trend, 1 on average.
pub(super) fn week_shape(days: &[Observation], fit: &Fit) -> [f64; 7] {
    let mut ratios: [Vec<f64>; 7] = Default::default();
    for day in days {
        let trend = fit.at(day.x);
        if trend > 0.0 {
            ratios[weekday_of(day.date)].push(day.y / trend);
        }
    }
    // The middle one: a single raid doesn't make Saturdays.
    let usual = ratios.map(median);
    let seen: Vec<f64> = usual.iter().copied().flatten().collect();
    let average = seen.iter().sum::<f64>() / seen.len().max(1) as f64;
    if average <= 0.0 {
        return [1.0; 7];
    }
    // A day may neither cancel the trend nor triple it.
    usual.map(|ratio| ratio.map_or(1.0, |ratio| (ratio / average).clamp(0.4, 2.5)))
}
