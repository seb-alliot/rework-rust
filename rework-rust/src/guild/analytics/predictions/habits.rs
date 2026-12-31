//! When the server is alive: the day of the week, and the hour.
use runique::prelude::Serialize;

use super::{DAYS, Day, SURE_DAYS, weekday_of};
use base_writing::format::rounded;

/// When the server is the most alive, and the least.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Habits {
    busiest_day: &'static str,
    quietest_day: &'static str,
    busiest_hour: usize,
    quietest_hour: usize,
    weekday_averages: Vec<f64>,
    hourly_averages: Vec<f64>,
    low_confidence: bool,
}

/// The day of the week and the hour of the server's clock when it is the most
/// alive, and the least.
pub(super) fn habits(days: &[Day], by_hour: &[i64; 24]) -> Habits {
    // Averages, not totals: a month holds five of some days and four of others.
    let mut sums = [0_i64; 7];
    let mut counts = [0_i64; 7];
    for day in days {
        let weekday = weekday_of(day.date);
        sums[weekday] += i64::from(day.messages);
        counts[weekday] += 1;
    }
    let by_weekday: Vec<(usize, f64)> = (0..7)
        .map(|day| (day, sums[day] as f64 / counts[day].max(1) as f64))
        .collect();
    let seen: Vec<(usize, f64)> = by_weekday
        .iter()
        .copied()
        .filter(|(day, _)| counts[*day] > 0)
        .collect();
    let observed = days.len().max(1) as f64;
    let by_hour: Vec<(usize, f64)> = by_hour
        .iter()
        .map(|messages| *messages as f64 / observed)
        .enumerate()
        .collect();

    let (busiest_day, quietest_day) = highest_and_lowest(&seen);
    let (busiest_hour, quietest_hour) = highest_and_lowest(&by_hour);
    let shown = |averages: &[(usize, f64)]| -> Vec<f64> {
        averages
            .iter()
            .map(|(_, average)| rounded(average * 10.0) / 10.0)
            .collect()
    };
    Habits {
        busiest_day: DAYS[busiest_day],
        quietest_day: DAYS[quietest_day],
        busiest_hour,
        quietest_hour,
        weekday_averages: shown(&by_weekday),
        hourly_averages: shown(&by_hour),
        low_confidence: days.len() < SURE_DAYS,
    }
}

/// Where the highest value is, then the lowest, the first of equals.
fn highest_and_lowest(values: &[(usize, f64)]) -> (usize, usize) {
    let lowest = values.iter().min_by(|one, other| one.1.total_cmp(&other.1));
    // The last of equals is taken: read backwards, it is the first.
    let highest = values
        .iter()
        .rev()
        .max_by(|one, other| one.1.total_cmp(&other.1));
    (
        highest.map_or(0, |(place, _)| *place),
        lowest.map_or(0, |(place, _)| *place),
    )
}
