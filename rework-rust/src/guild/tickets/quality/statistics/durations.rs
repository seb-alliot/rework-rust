//! The averages and the shares.
use chrono::{NaiveDate, NaiveTime, Offset, TimeDelta, TimeZone};
use chrono_tz::Tz;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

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

/// A quantile by linear interpolation, `None` without any value.
pub(super) fn quantile(values: &[f64], share: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let place = (sorted.len() - 1) as f64 * share;
    let (lower, upper) = (place.floor() as usize, place.ceil() as usize);
    let value = sorted[lower] + (sorted[upper] - sorted[lower]) * (place - lower as f64);
    Some(rounded(value))
}

/// Durations in minutes summed up: how many, the median, the 90th percentile.
pub(super) fn durations(minutes: &[f64]) -> Value {
    json!({
        "count": minutes.len(),
        "median": quantile(minutes, 0.5),
        "p90": quantile(minutes, 0.9),
    })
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
pub(super) struct InOrder<T> {
    places: HashMap<String, usize>,
    pub(super) entries: Vec<(String, T)>,
}

impl<T: Default> InOrder<T> {
    pub(super) fn new() -> Self {
        Self {
            places: HashMap::new(),
            entries: Vec::new(),
        }
    }

    pub(super) fn entry(&mut self, name: &str) -> &mut T {
        let place = match self.places.get(name) {
            Some(place) => *place,
            None => {
                self.places.insert(name.to_string(), self.entries.len());
                self.entries.push((name.to_string(), T::default()));
                self.entries.len() - 1
            }
        };
        &mut self.entries[place].1
    }
}
