//! What comes back every week or every month, at an hour of the server's time zone.
use runique::{
    chrono::{
        Datelike, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeDelta, TimeZone, Timelike, Utc,
    },
    chrono_tz::{Europe::Paris, Tz},
};

/// The days looked ahead for the next time: two months.
const DAYS_AHEAD: i64 = 62;

/// Whether the clocks of Paris show `hour`. The tasks of the bot are planned on the clock of
/// the machine: one meant for an hour of Paris starts every hour and only goes on at that one.
pub fn is_hour_in_paris(hour: u32) -> bool {
    Utc::now().with_timezone(&Paris).hour() == hour
}

/// Every week on `weekday`, 0 being Sunday, or every month on `month_day`.
pub struct Rhythm {
    pub is_monthly: bool,
    pub weekday: i32,
    pub month_day: i32,
    pub hour: i32,
}

impl Rhythm {
    /// The next time after `now`, when the clocks of `zone` show the hour.
    pub fn next_after(&self, now: NaiveDateTime, zone: Tz) -> NaiveDateTime {
        let today = zone.from_utc_datetime(&now).date_naive();
        (0..=DAYS_AHEAD)
            .map(|days| today + TimeDelta::days(days))
            .filter(|day| {
                if self.is_monthly {
                    day.day() as i32 == self.month_day
                } else {
                    day.weekday().num_days_from_sunday() as i32 == self.weekday
                }
            })
            .map(|day| instant_of(zone, day, self.hour))
            .find(|instant| *instant > now)
            // Checked settings always find a day: a week later, as the bot does.
            .unwrap_or(now + TimeDelta::days(7))
    }
}

/// The instant the clocks of `zone` show `hour` on `day`. The offset is read
/// again at the instant found: on the day the clocks change, the morning
/// hasn't the evening's.
pub fn instant_of(zone: Tz, day: NaiveDate, hour: i32) -> NaiveDateTime {
    instant_at(
        zone,
        day.and_time(NaiveTime::MIN) + TimeDelta::hours(i64::from(hour)),
    )
}

/// [`instant_of`], to the minute.
pub fn instant_at(zone: Tz, on_the_clock: NaiveDateTime) -> NaiveDateTime {
    let ahead = |at: NaiveDateTime| {
        let seconds = zone.offset_from_utc_datetime(&at).fix().local_minus_utc();
        TimeDelta::seconds(i64::from(seconds))
    };
    let guess = on_the_clock - ahead(on_the_clock);
    on_the_clock - ahead(guess)
}

/// The day a yearly date is celebrated in `year`: the 29th of February becomes the 1st of
/// March when there is none.
fn celebrated(day: i32, month: i32, year: i32) -> Option<NaiveDate> {
    let (day, month) = (u32::try_from(day).ok()?, u32::try_from(month).ok()?);
    NaiveDate::from_ymd_opt(year, month, day).or_else(|| {
        let is_leap_day = (day, month) == (29, 2);
        NaiveDate::from_ymd_opt(year, 3, 1).filter(|_| is_leap_day)
    })
}

/// When a yearly date is celebrated next, `today` included.
pub fn next_celebration(day: i32, month: i32, today: NaiveDate) -> Option<NaiveDate> {
    let this_year = celebrated(day, month, today.year())?;
    if this_year < today {
        celebrated(day, month, today.year() + 1)
    } else {
        Some(this_year)
    }
}
