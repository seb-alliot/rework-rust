//! The averages and the shares.
use runique::chrono::{NaiveDate, NaiveTime, Offset, TimeDelta, TimeZone};
use runique::chrono_tz::Tz;
use runique::prelude::{Serialize, *};

/// The day of an instant in the reader's time zone.
pub(super) fn day_of(zone: Tz, at: NaiveDateTime) -> NaiveDate {
    zone.from_utc_datetime(&at).date_naive()
}

/// The instant a day starts in the time zone. The offset is read again at the
/// instant found: on the day the clocks change, midnight hasn't noon's.
pub(super) fn start_of(zone: Tz, day: NaiveDate) -> NaiveDateTime {
    let utc_midnight = day.and_time(NaiveTime::MIN);
    let ahead = |at: NaiveDateTime| {
        let seconds = zone.offset_from_utc_datetime(&at).fix().local_minus_utc();
        TimeDelta::seconds(i64::from(seconds))
    };
    let guess = utc_midnight - ahead(utc_midnight);
    utc_midnight - ahead(guess)
}

pub(super) fn minutes_between(from: NaiveDateTime, to: NaiveDateTime) -> f64 {
    ((to - from).num_milliseconds() as f64 / 60_000.0).max(0.0)
}

fn rounded(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn sorted(values: &[f64]) -> Vec<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
}

/// A quantile of values already sorted, by linear interpolation; `None` without any.
fn quantile_of_sorted(sorted: &[f64], share: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let place = (sorted.len() - 1) as f64 * share;
    let (lower, upper) = (place.floor() as usize, place.ceil() as usize);
    let value = sorted[lower] + (sorted[upper] - sorted[lower]) * (place - lower as f64);
    Some(rounded(value))
}

/// The value half of `values` are under, `None` without any.
pub(super) fn median(values: &[f64]) -> Option<f64> {
    quantile_of_sorted(&sorted(values), 0.5)
}

/// Durations in minutes summed up: how many, the median, the 90th percentile.
#[derive(Serialize)]
pub struct Durations {
    count: usize,
    median: Option<f64>,
    p90: Option<f64>,
}

pub(super) fn durations(minutes: &[f64]) -> Durations {
    let sorted = sorted(minutes);
    Durations {
        count: sorted.len(),
        median: quantile_of_sorted(&sorted, 0.5),
        p90: quantile_of_sorted(&sorted, 0.9),
    }
}

pub(super) fn average(ratings: &[f64]) -> Option<f64> {
    (!ratings.is_empty()).then(|| rounded(ratings.iter().sum::<f64>() / ratings.len() as f64))
}

/// A percentage with one decimal, `None` when nothing was measured.
pub(super) fn share_kept(kept: usize, measured: usize) -> Option<f64> {
    (measured > 0).then(|| (kept as f64 / measured as f64 * 1000.0).round() / 10.0)
}

/// Entries under a name, in the order they first came: ties keep it once
/// sorted, as the page expects.
pub(super) struct InOrder<'a, T> {
    places: HashMap<&'a str, usize>,
    pub(super) entries: Vec<(&'a str, T)>,
}

impl<'a, T: Default> InOrder<'a, T> {
    pub(super) fn new() -> Self {
        Self {
            places: HashMap::new(),
            entries: Vec::new(),
        }
    }

    pub(super) fn entry(&mut self, name: &'a str) -> &mut T {
        let place = *self.places.entry(name).or_insert_with(|| {
            self.entries.push((name, T::default()));
            self.entries.len() - 1
        });
        &mut self.entries[place].1
    }
}
