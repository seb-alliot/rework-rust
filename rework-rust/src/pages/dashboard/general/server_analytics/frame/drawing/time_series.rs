//! Days gathered by week or month, averaged, smoothed, and the next ones
//! foreseen: what the curves of Analytics are drawn from.
use runique::chrono::{Datelike, Duration, NaiveDate};

/// Under it, the period is too short to foresee anything.
pub const FORECAST_LEAST_DAYS: usize = 28;
/// The days compared to say whether a curve rises.
const TREND_MOST_DAYS: usize = 7;
const TREND_LEAST_VALUES: usize = 4;
/// How far the likely values go around the foreseen one.
const LIKELY_SPREAD: f64 = 1.28;

/// The step of a curve as asked; `Auto` lets the period choose it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Auto,
    Hour,
    Day,
    Week,
    Month,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Aggregate {
    Sum,
    Average,
}

/// The values of several days counted as one.
pub struct Bucket {
    /// Its first day.
    pub key: String,
    pub indices: Vec<usize>,
}

/// What a foreseen curve holds, one value for each day after the last.
pub struct Forecast {
    pub dates: Vec<String>,
    pub values: Vec<f64>,
    pub low: Vec<f64>,
    pub high: Vec<f64>,
}

impl Step {
    pub fn of(asked: Option<&str>) -> Self {
        match asked {
            Some("hour") => Self::Hour,
            Some("day") => Self::Day,
            Some("week") => Self::Week,
            Some("month") => Self::Month,
            _ => Self::Auto,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        }
    }

    /// The step used: never `Auto`, and an hour only when hours were read.
    pub fn resolved(self, days: u32, has_hours: bool) -> Self {
        match self {
            Self::Hour if has_hours => Self::Hour,
            Self::Hour => Self::Day,
            Self::Auto if days <= 2 && has_hours => Self::Hour,
            Self::Auto if days <= 92 => Self::Day,
            Self::Auto => Self::Week,
            step => step,
        }
    }

    /// The values a smoothed curve averages.
    pub fn smoothing_window(self) -> usize {
        match self {
            Self::Hour => 24,
            Self::Week => 4,
            Self::Month => 3,
            Self::Auto | Self::Day => 7,
        }
    }
}

fn parse(key: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()
}

fn key_of(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// The Monday of the week of `key`.
fn week_start(key: &str) -> String {
    parse(key).map_or_else(
        || key.to_string(),
        |date| {
            let since_monday = i64::from(date.weekday().num_days_from_monday());
            key_of(date - Duration::days(since_monday))
        },
    )
}

/// The days of `dates` gathered by `step`; a day stays alone at the step of a day.
pub fn bucket_days(dates: &[String], step: Step) -> Vec<Bucket> {
    if !matches!(step, Step::Week | Step::Month) {
        return dates
            .iter()
            .enumerate()
            .map(|(at, key)| Bucket {
                key: key.clone(),
                indices: vec![at],
            })
            .collect();
    }
    let mut buckets: Vec<Bucket> = Vec::new();
    for (at, date) in dates.iter().enumerate() {
        let key = if step == Step::Week {
            week_start(date)
        } else {
            format!("{}-01", date.get(..7).unwrap_or(date))
        };
        match buckets.iter_mut().find(|bucket| bucket.key == key) {
            Some(bucket) => bucket.indices.push(at),
            None => buckets.push(Bucket {
                key,
                indices: vec![at],
            }),
        }
    }
    buckets
}

pub fn aggregate(values: &[f64], buckets: &[Bucket], how: Aggregate) -> Vec<f64> {
    buckets
        .iter()
        .map(|bucket| {
            let sum: f64 = bucket
                .indices
                .iter()
                .map(|at| values.get(*at).copied().unwrap_or_default())
                .sum();
            match how {
                Aggregate::Sum => sum,
                Aggregate::Average if bucket.indices.is_empty() => 0.0,
                Aggregate::Average => round_to_tenth(sum / bucket.indices.len() as f64),
            }
        })
        .collect()
}

/// Each value averaged with those before it, over `window` values.
pub fn moving_average(values: &[f64], window: usize) -> Vec<Option<f64>> {
    (0..values.len())
        .map(|at| {
            let around = &values[(at + 1).saturating_sub(window)..=at];
            Some(round_to_tenth(
                around.iter().sum::<f64>() / around.len() as f64,
            ))
        })
        .collect()
}

/// How much the last days moved from the first ones, in percent; `None` when
/// they started from nothing.
pub fn trend_percent(values: &[f64]) -> Option<f64> {
    if values.len() < TREND_LEAST_VALUES {
        return None;
    }
    let count = TREND_MOST_DAYS.min(values.len() / 2);
    let first = values[..count].iter().sum::<f64>() / count as f64;
    let last = values[values.len() - count..].iter().sum::<f64>() / count as f64;
    if first == 0.0 {
        return (last == 0.0).then_some(0.0);
    }
    Some((last - first) / first * 100.0)
}

/// The mean of the same weekday over the four weeks before `at`.
fn seasonal_mean(values: &[f64], at: usize) -> Option<f64> {
    let same_days: Vec<f64> = [7, 14, 21, 28]
        .iter()
        .filter_map(|lag| {
            at.checked_sub(*lag)
                .and_then(|day| values.get(day))
                .copied()
        })
        .collect();
    (same_days.len() >= 3).then(|| same_days.iter().sum::<f64>() / same_days.len() as f64)
}

/// The `horizon` days after `dates`, from the same weekdays before and the
/// pace of the last two weeks.
pub fn forecast(daily: &[f64], dates: &[String], horizon: usize) -> Option<Forecast> {
    if daily.len() < FORECAST_LEAST_DAYS || horizon == 0 || dates.len() != daily.len() {
        return None;
    }
    let sum = |values: &[f64]| values.iter().sum::<f64>();
    let recent = sum(&daily[daily.len() - 14..]);
    let before = sum(&daily[daily.len() - 28..daily.len() - 14]);
    let pace = if before > 0.0 {
        (recent / before).clamp(0.75, 1.25)
    } else {
        1.0
    };
    let errors: Vec<f64> = (daily.len() - 15..daily.len())
        .filter_map(|at| seasonal_mean(daily, at).map(|expected| daily[at] - expected))
        .collect();
    let spread = if errors.len() > 1 {
        (errors.iter().map(|error| error * error).sum::<f64>() / (errors.len() - 1) as f64).sqrt()
    } else {
        0.0
    };
    let last = parse(dates.last()?)?;
    let mut series = daily.to_vec();
    let mut out = Forecast {
        dates: Vec::new(),
        values: Vec::new(),
        low: Vec::new(),
        high: Vec::new(),
    };
    for ahead in 1..=horizon {
        let value = (seasonal_mean(&series, series.len()).unwrap_or_default() * pace)
            .round()
            .max(0.0);
        series.push(value);
        out.dates.push(key_of(last + Duration::days(ahead as i64)));
        out.values.push(value);
        out.low
            .push((value - LIKELY_SPREAD * spread).round().max(0.0));
        out.high.push((value + LIKELY_SPREAD * spread).round());
    }
    Some(out)
}

/// The days left in the month of `key`, after it.
pub fn days_left_in_month(key: &str) -> usize {
    let Some(date) = parse(key) else { return 0 };
    let next_month = if date.month() == 12 {
        NaiveDate::from_ymd_opt(date.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(date.year(), date.month() + 1, 1)
    };
    next_month.map_or(0, |next| (next - date).num_days().max(1) as usize - 1)
}

fn round_to_tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}
