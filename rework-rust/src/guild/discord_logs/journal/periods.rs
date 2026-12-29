//! The period a reading covers, and the parts it is cut in.
use runique::chrono::{Datelike, Days, Months, NaiveDate, NaiveTime, TimeDelta, TimeZone};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::Instant;
use base_writing::sent_values::date_in;

/// The longest period read.
pub const MOST_DAYS: i64 = 365;
const USUAL_DAYS: i64 = 30;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Clone, Copy)]
pub enum Period {
    /// The last days, up to now.
    Last(i64),
    Between(Instant, Instant),
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Day,
    Week,
    Month,
}

#[derive(Clone, Copy)]
pub struct Span {
    pub from: Instant,
    /// Not in it.
    pub to: Instant,
    pub unit: Unit,
}

/// A day, a week or a month; the first and the last stop where the period does.
pub struct Part {
    /// `2026-12-21`, its first day, or `2026-12` for a month.
    pub key: String,
    pub from: Instant,
    pub to: Instant,
}

impl Period {
    /// An unknown length is the usual one.
    pub fn asked(length: &str, from: &str, to: &str) -> Self {
        match length {
            "7" => Self::Last(7),
            "90" => Self::Last(90),
            "custom" => date_in(from)
                .zip(date_in(to))
                .filter(|(from, to)| from < to)
                .map_or(Self::Last(USUAL_DAYS), |(from, to)| {
                    Self::Between(from.and_utc(), to.and_utc())
                }),
            _ => Self::Last(USUAL_DAYS),
        }
    }

    pub fn span(self, now: Instant) -> Span {
        let (from, to, days) = match self {
            Self::Last(days) => (now - TimeDelta::days(days), now, days),
            Self::Between(from, to) => {
                let to = to.min(now);
                let days = (to - from).num_seconds().div_euclid(SECONDS_PER_DAY);
                let is_exact = (to - from).num_seconds() % SECONDS_PER_DAY == 0;
                (from, to, (days + i64::from(!is_exact)).max(1))
            }
        };
        Span {
            from: from.max(to - TimeDelta::days(MOST_DAYS)),
            to,
            unit: match days {
                ..=14 => Unit::Day,
                15..=90 => Unit::Week,
                _ => Unit::Month,
            },
        }
    }
}

impl Span {
    /// The start of the period as long just before.
    pub fn previous_from(&self) -> Instant {
        self.from - (self.to - self.from)
    }

    /// Cut at the midnights of `zone`, a week starting on Monday.
    pub fn parts(&self, zone: &Tz) -> Vec<Part> {
        let first = self.from.with_timezone(zone).date_naive();
        let mut day = match self.unit {
            Unit::Day => first,
            Unit::Week => first - Days::new(first.weekday().num_days_from_monday().into()),
            Unit::Month => first.with_day(1).unwrap_or(first),
        };
        let mut parts = Vec::new();
        loop {
            let start = midnight(day, zone);
            let next = match self.unit {
                Unit::Day => day.checked_add_days(Days::new(1)),
                Unit::Week => day.checked_add_days(Days::new(7)),
                Unit::Month => day.checked_add_months(Months::new(1)),
            };
            let Some(next) = next.filter(|_| start < self.to) else {
                return parts;
            };
            parts.push(Part {
                key: self.unit.key_of(day),
                from: start.max(self.from),
                to: midnight(next, zone).min(self.to),
            });
            day = next;
        }
    }
}

impl Unit {
    fn key_of(self, day: NaiveDate) -> String {
        let form = if self == Self::Month {
            "%Y-%m"
        } else {
            "%Y-%m-%d"
        };
        day.format(form).to_string()
    }
}

/// The first instant of a day, which a change to summer time may push back.
pub fn midnight(day: NaiveDate, zone: &Tz) -> Instant {
    let written = day.and_time(NaiveTime::MIN);
    let first = |at| zone.from_local_datetime(&at).earliest();
    first(written)
        .or_else(|| first(written + TimeDelta::hours(1)))
        .map_or_else(|| written.and_utc(), |at| at.with_timezone(&Utc))
}
