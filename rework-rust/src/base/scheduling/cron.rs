//! The times a task falls on, from its five cron fields: minute, hour, day of
//! the month, month, day of the week (`workflow/cron.ts`).
//!
//! `*`, a value, a list, a range and a step are read; anything else is refused
//! rather than misread.
use std::collections::BTreeSet;

use runique::chrono::{Datelike, Local, TimeDelta, TimeZone, Timelike};
use runique::chrono_tz::Tz;
use runique::prelude::NaiveDateTime;

/// The least and the most of each field. Sunday is 0 and 7.
const LIMITS: [(u32, u32); 5] = [(0, 59), (0, 23), (1, 31), (1, 12), (0, 7)];

struct Field {
    values: BTreeSet<u32>,
    /// Written with a star, a step after it or not: a day left to the star
    /// doesn't widen the other one.
    has_star: bool,
}

struct Cron {
    minutes: Field,
    hours: Field,
    days: Field,
    months: Field,
    weekdays: Field,
}

fn whole_number(text: &str) -> Option<u32> {
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    // Too long for a number: beyond every limit anyway.
    is_number.then(|| text.parse().unwrap_or(u32::MAX))
}

fn field(written: &str, (least, most): (u32, u32)) -> Option<Field> {
    let mut read = Field {
        values: BTreeSet::new(),
        has_star: false,
    };
    for part in written.split(',') {
        let (spec, step) = match part.split_once('/') {
            Some((spec, step)) => (spec, Some(whole_number(step).filter(|step| *step > 0)?)),
            None => (part, None),
        };
        let (from, to) = if spec == "*" {
            read.has_star = true;
            (least, most)
        } else if let Some((from, to)) = spec.split_once('-') {
            (whole_number(from)?, whole_number(to)?)
        } else {
            let from = whole_number(spec)?;
            // `5/2` starts at 5 and goes to the end.
            (from, if step.is_some() { most } else { from })
        };
        if from < least || to > most || from > to {
            return None;
        }
        let step = usize::try_from(step.unwrap_or(1)).unwrap_or(usize::MAX);
        read.values.extend((from..=to).step_by(step));
    }
    Some(read)
}

fn read(expression: &str) -> Option<Cron> {
    let fields: Vec<Field> = expression
        .split_whitespace()
        .enumerate()
        .map(|(at, written)| field(written, *LIMITS.get(at)?))
        .collect::<Option<_>>()?;
    let [minutes, hours, days, months, mut weekdays] = <[Field; 5]>::try_from(fields).ok()?;
    if weekdays.values.remove(&7) {
        weekdays.values.insert(0);
    }
    Some(Cron {
        minutes,
        hours,
        days,
        months,
        weekdays,
    })
}

impl Cron {
    /// Whether the task runs within the hour `at` starts, minutes aside.
    fn runs_within(&self, at: &(impl Datelike + Timelike)) -> bool {
        if !self.hours.values.contains(&at.hour()) || !self.months.values.contains(&at.month()) {
            return false;
        }
        let is_day = self.days.values.contains(&at.day());
        let weekday = at.weekday().num_days_from_sunday();
        let is_weekday = self.weekdays.values.contains(&weekday);
        // Two days written without a star are two ways to be the right day.
        if self.days.has_star || self.weekdays.has_star {
            is_day && is_weekday
        } else {
            is_day || is_weekday
        }
    }
}

/// Whether `expression` can be read.
pub fn is_valid(expression: &str) -> bool {
    read(expression).is_some()
}

/// Whether `expression` falls on `minute`, read on the clock of `zone`: never for one that
/// can't be read.
pub fn falls_on(expression: &str, minute: NaiveDateTime, zone: Tz) -> bool {
    let at = zone.from_utc_datetime(&minute);
    read(expression)
        .is_some_and(|cron| cron.minutes.values.contains(&at.minute()) && cron.runs_within(&at))
}

/// The times between `from` and `to` the task falls on, `most` at the most.
///
/// Read on this machine's clock, as the bot, whose timers follow its own.
/// As in the bot, an hour skipped or lived twice when the clocks
/// change is read once.
pub fn occurrences(
    expression: &str,
    from: NaiveDateTime,
    to: NaiveDateTime,
    most: usize,
) -> Vec<NaiveDateTime> {
    let mut found = Vec::new();
    let Some(cron) = read(expression) else {
        return found;
    };
    let here = Local.from_utc_datetime(&from);
    let into_the_hour = TimeDelta::minutes(i64::from(here.minute()))
        + TimeDelta::seconds(i64::from(from.second()))
        + TimeDelta::nanoseconds(i64::from(from.nanosecond()));
    let mut hour = from - into_the_hour;
    while hour <= to {
        if cron.runs_within(&Local.from_utc_datetime(&hour)) {
            let times = cron.minutes.values.iter();
            let times = times.map(|minute| hour + TimeDelta::minutes(i64::from(*minute)));
            found.extend(times.filter(|at| (from..=to).contains(at)));
            if found.len() >= most {
                found.truncate(most);
                return found;
            }
        }
        hour += TimeDelta::hours(1);
    }
    found
}
