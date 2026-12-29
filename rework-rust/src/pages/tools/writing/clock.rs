//! Days and hours on the server's clock, as the planning and other pages write them.
use runique::chrono::{
    Datelike, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone, Timelike,
};
use runique::chrono_tz::Tz;
use runique::{
    prelude::{DateTime, Utc},
    translation::current_lang,
};

pub const MINUTES_PER_DAY: i64 = 24 * 60;
/// What a field `datetime-local` holds.
const FIELD_FORM: &str = "%Y-%m-%dT%H:%M";

const WEEKDAYS: [[&str; 7]; 2] = [
    [
        "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
    ],
    [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ],
];
const MONTHS: [[&str; 12]; 2] = [
    [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ],
    [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
];
const SHORT_MONTHS: [[&str; 12]; 2] = [
    [
        "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
        "déc.",
    ],
    [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],
];

#[derive(Clone, Copy)]
pub struct Clock {
    pub zone: Tz,
    pub now: DateTime<Utc>,
}

impl Clock {
    pub fn today(&self) -> NaiveDate {
        self.date(&self.now)
    }

    pub fn date(&self, at: &DateTime<Utc>) -> NaiveDate {
        at.with_timezone(&self.zone).date_naive()
    }

    /// The minutes gone by in its day.
    pub fn minutes(&self, at: &DateTime<Utc>) -> i64 {
        let at = at.with_timezone(&self.zone);
        i64::from(at.hour() * 60 + at.minute())
    }

    /// `18:30`
    pub fn time(&self, at: &DateTime<Utc>) -> String {
        at.with_timezone(&self.zone).format("%H:%M").to_string()
    }

    /// The instant of a time written on this clock. One that the change to
    /// summer time skips is that of an hour later.
    pub fn instant(&self, written: NaiveDateTime) -> DateTime<Utc> {
        self.zone
            .from_local_datetime(&written)
            .earliest()
            .or_else(|| {
                self.zone
                    .from_local_datetime(&(written + TimeDelta::hours(1)))
                    .earliest()
            })
            .map_or_else(|| written.and_utc(), |at| at.with_timezone(&Utc))
    }

    pub fn midnight(&self, day: NaiveDate) -> DateTime<Utc> {
        self.instant(day.and_time(NaiveTime::MIN))
    }

    /// As a field `datetime-local` holds it.
    pub fn field(&self, at: &DateTime<Utc>) -> String {
        at.with_timezone(&self.zone).format(FIELD_FORM).to_string()
    }

    /// The same clock elsewhere: a meeting may have its own.
    pub fn elsewhere(&self, zone: Option<&str>) -> Self {
        let zone = zone.and_then(|name| name.parse().ok());
        Self {
            zone: zone.unwrap_or(self.zone),
            ..*self
        }
    }
}

pub fn read_day(written: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(written, "%Y-%m-%d").ok()
}

pub fn read_field(written: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(written, FIELD_FORM).ok()
}

pub fn monday_of(day: NaiveDate) -> NaiveDate {
    day - TimeDelta::days(i64::from(day.weekday().num_days_from_monday()))
}

pub fn is_weekend(day: NaiveDate) -> bool {
    day.weekday().num_days_from_monday() > 4
}

fn language() -> usize {
    usize::from(current_lang().code() != "fr")
}

/// `déc.`, or `Dec`. `month0`: 0 for January.
pub(super) fn short_month(month0: u32) -> &'static str {
    SHORT_MONTHS[language()][month0 as usize]
}

/// `janvier`, or `January`, then the others.
pub fn month_names() -> &'static [&'static str; 12] {
    &MONTHS[language()]
}

pub fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// `Lun.`, or `Mon`
pub fn short_weekday(day: NaiveDate) -> String {
    let name = WEEKDAYS[language()][day.weekday().num_days_from_monday() as usize];
    // Those of both languages start with three plain letters.
    let short = &name[..3];
    if language() == 0 {
        format!("{}.", capitalized(short))
    } else {
        short.to_owned()
    }
}

/// `21 déc.`, or `Dec 21`
pub fn short_day(day: NaiveDate) -> String {
    let month = short_month(day.month0());
    if language() == 0 {
        format!("{} {month}", day.day())
    } else {
        format!("{month} {}", day.day())
    }
}

/// `21 décembre`, or `December 21`
pub fn day_of_month(day: NaiveDate) -> String {
    let month = MONTHS[language()][day.month0() as usize];
    if language() == 0 {
        format!("{} {month}", day.day())
    } else {
        format!("{month} {}", day.day())
    }
}

/// `21 décembre 2026`, or `December 21, 2026`
pub fn day_and_year(day: NaiveDate) -> String {
    let comma = if language() == 0 { "" } else { "," };
    format!("{}{comma} {}", day_of_month(day), day.year())
}

/// `demain`, `dans 3 jours`: a day to come.
pub fn days_from_now(days: i64) -> String {
    match (language(), days) {
        (0, 1) => "demain".to_owned(),
        (0, 2) => "après-demain".to_owned(),
        (0, _) => format!("dans {days} jours"),
        (_, 1) => "tomorrow".to_owned(),
        _ => format!("in {days} days"),
    }
}

/// `lundi`, or `Monday`. `from_monday`: 0 for Monday.
pub fn weekday_name(from_monday: usize) -> &'static str {
    WEEKDAYS[language()][from_monday % 7]
}

/// `Lundi 21 décembre`, or `Monday, December 21`
pub fn long_day(day: NaiveDate) -> String {
    let name = WEEKDAYS[language()][day.weekday().num_days_from_monday() as usize];
    if language() == 0 {
        format!("{} {}", capitalized(name), day_of_month(day))
    } else {
        format!("{name}, {}", day_of_month(day))
    }
}

/// `Décembre 2026`
pub fn month_and_year(day: NaiveDate) -> String {
    let month = MONTHS[language()][day.month0() as usize];
    format!("{} {}", capitalized(month), day.year())
}

/// `45 min`, `1 h 30`; empty for a whole day or more.
pub fn duration(start: &DateTime<Utc>, end: &DateTime<Utc>) -> String {
    let minutes = (*end - *start).num_minutes();
    if !(1..MINUTES_PER_DAY).contains(&minutes) {
        return String::new();
    }
    length(minutes)
}

/// `45 min`, `1 h 30`, `24 h`.
pub fn length(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, rest) => format!("{rest} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, rest) => format!("{hours} h {rest:02}"),
    }
}
