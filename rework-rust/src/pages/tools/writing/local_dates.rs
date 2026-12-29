//! The dates a page writes where the browser is, as the Svelte dashboard did:
//! the server writes them in its own timezone, `shared/dates/local_dates.js`
//! writes them again. Shown by `components/data/local_date.html`.
use runique::chrono::{Datelike, NaiveDate};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    clock::{day_and_year, short_month},
    translated_texts::{text, text_with},
};

/// How a date is written; the script knows the same names.
#[derive(Clone, Copy)]
pub enum Written {
    /// `21 déc.`
    ShortDay,
    /// `21 déc. 2026`
    Day,
    /// `21 décembre 2026`
    LongDay,
    /// `21/12/2026`
    Numbers,
    /// `21/12 18:30`
    NumbersAndTime,
    /// `21 déc. 18:30`
    Moment,
    /// `21 déc. 2026 18:30`
    DayAndTime,
    /// `21/12/2026 18:30:05`
    Precise,
}

#[derive(Clone, Serialize)]
pub struct LocalDate {
    /// Empty for a date the bot doesn't have.
    iso: String,
    form: &'static str,
    text: String,
}

impl LocalDate {
    pub fn of(date: &DateTime<Utc>, written: Written, zone: &Tz) -> Self {
        let local = date.with_timezone(zone);
        let month = short_month(local.month0());
        let day = local.format("%-d");
        let (form, text) = match written {
            Written::ShortDay => ("short", format!("{day} {month}")),
            Written::Day => ("day", format!("{day} {month} {}", local.format("%Y"))),
            Written::LongDay => ("long", day_and_year(local.date_naive())),
            Written::Numbers => ("numbers", local.format("%d/%m/%Y").to_string()),
            Written::NumbersAndTime => ("numbers-time", local.format("%d/%m %H:%M").to_string()),
            Written::Moment => ("moment", format!("{day} {month} {}", local.format("%H:%M"))),
            Written::DayAndTime => (
                "day-time",
                format!("{day} {month} {}", local.format("%Y %H:%M")),
            ),
            Written::Precise => ("precise", local.format("%d/%m/%Y %H:%M:%S").to_string()),
        };
        Self {
            iso: date.to_rfc3339(),
            form,
            text,
        }
    }

    /// `missing`: the text of a date the bot doesn't have.
    pub fn or(date: Option<&DateTime<Utc>>, written: Written, zone: &Tz, missing: &str) -> Self {
        match date {
            Some(date) => Self::of(date, written, zone),
            None => Self::said(text(missing)),
        }
    }

    /// `2026-12-21`, a day of the statistics: noon, which is that day wherever the
    /// browser is, or nearly.
    pub fn of_day(key: &str, written: Written, zone: &Tz) -> Self {
        let noon = key
            .parse::<NaiveDate>()
            .ok()
            .and_then(|day| day.and_hms_opt(12, 0, 0));
        match noon {
            Some(noon) => Self::of(&noon.and_utc(), written, zone),
            None => Self::said(key.to_string()),
        }
    }

    /// `mardi 23 déc.`, as the server already wrote it.
    pub fn weekday(date: &DateTime<Utc>, text: String) -> Self {
        Self {
            iso: date.to_rfc3339(),
            form: "weekday",
            text,
        }
    }

    /// `18:30`, the same.
    pub fn time(date: &DateTime<Utc>, text: String) -> Self {
        Self {
            form: "time",
            ..Self::weekday(date, text)
        }
    }

    /// `18:30:05`, the same.
    pub fn exact_time(date: &DateTime<Utc>, text: String) -> Self {
        Self {
            form: "exact-time",
            ..Self::weekday(date, text)
        }
    }

    /// As the server writes it, for a sentence.
    pub fn written(self) -> String {
        self.text
    }

    /// Some words in place of a date.
    pub fn said(text: String) -> Self {
        Self {
            iso: String::new(),
            form: "",
            text,
        }
    }
}

/// How long ago `date` was for a week, then its day: the detailed file of a
/// member writes its dates so.
pub fn relative(date: Option<&DateTime<Utc>>, zone: &Tz) -> LocalDate {
    let Some(date) = date else {
        return LocalDate::said(text("mcm_never"));
    };
    let minutes = (Utc::now() - date).num_minutes();
    let ago =
        |name: &str, count: i64| LocalDate::said(text_with(name, &[("n", &count.to_string())]));
    match minutes {
        ..1 => LocalDate::said(text("mcm_just_now")),
        1..60 => ago("mcm_ago_minutes", minutes),
        60..1440 => ago("mcm_ago_hours", minutes / 60),
        1440..10_080 => ago("mcm_ago_days", minutes / 1440),
        _ => LocalDate::of(date, Written::ShortDay, zone),
    }
}

/// A sentence around a date, `Arrivé le {date}`: shown by `dated_text`.
#[derive(Serialize)]
pub struct DatedText {
    before: String,
    date: LocalDate,
    /// Between the date and its time, for `{date} à {time}`.
    between: String,
    time: Option<LocalDate>,
    after: String,
}

impl DatedText {
    pub fn of(name: &str, date: LocalDate) -> Self {
        Self::said(&text(name), date)
    }

    /// The same for a sentence already filled but for its `{date}`.
    pub fn said(said: &str, date: LocalDate) -> Self {
        let (before, after) = said.split_once("{date}").unwrap_or((said, ""));
        Self {
            before: before.to_string(),
            after: after.to_string(),
            ..Self::alone(date)
        }
    }

    /// A sentence with `{date}`, then `{time}`.
    pub fn at_time(name: &str, date: LocalDate, time: LocalDate) -> Self {
        Self::said_at_time(&text(name), date, time)
    }

    /// The same for a sentence already filled but for these two.
    pub fn said_at_time(said: &str, date: LocalDate, time: LocalDate) -> Self {
        let whole = Self::said(said, date);
        let (between, after) = whole
            .after
            .split_once("{time}")
            .unwrap_or((&whole.after, ""));
        Self {
            between: between.to_string(),
            after: after.to_string(),
            time: Some(time),
            ..whole
        }
    }

    /// The date and nothing around it.
    pub fn alone(date: LocalDate) -> Self {
        Self {
            before: String::new(),
            date,
            between: String::new(),
            time: None,
            after: String::new(),
        }
    }
}
