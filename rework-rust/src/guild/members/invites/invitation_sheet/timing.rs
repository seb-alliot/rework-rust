//! At what hour and on what day those a link brought came, on the clock of who reads.
use runique::chrono::{Datelike, Timelike};
use runique::chrono_tz::Tz;
use runique::prelude::serde_json::{Value, json};

use super::Join;

/// `labels` and `arrivals` are the days of the period and who came on each.
pub(super) fn of(joins: &[Join], labels: &[String], arrivals: &[u32], zone: Tz) -> Value {
    let (mut hourly, mut weekday) = ([0_u32; 24], [0_u32; 7]);
    for join in joins {
        let came = join.joined_at.and_utc().with_timezone(&zone);
        hourly[came.hour() as usize] += 1;
        weekday[came.weekday().num_days_from_monday() as usize] += 1;
    }
    let cumulative: Vec<u32> = arrivals
        .iter()
        .scan(0, |total, count| {
            *total += count;
            Some(*total)
        })
        .collect();
    json!({
        "hourly": hourly,
        "weekday": weekday,
        "cumulative": cumulative,
        "labels": labels,
        "peakHour": peak(&hourly),
        "peakWeekday": peak(&weekday),
    })
}

/// The place of the first highest count, none when nobody came.
fn peak(counts: &[u32]) -> Option<usize> {
    let highest = counts.iter().max().filter(|count| **count > 0)?;
    counts.iter().position(|count| count == highest)
}
