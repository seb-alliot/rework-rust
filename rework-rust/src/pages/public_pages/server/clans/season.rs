//! The season the clans fight for: its dates and what is left of it.
use runique::prelude::*;

use super::answer::Clans;
use crate::pages::{
    dashboard::shared::{
        local_dates::{DatedText, LocalDate, Written},
        translated_texts::{text, text_with},
    },
    public_pages::server::ZONE,
};

const MINUTES_PER_DAY: i64 = 24 * 60;

#[derive(Serialize)]
pub struct Season {
    /// Around its one or two dates, one after the other.
    dates: Vec<DatedText>,
    left: Option<Left>,
}

#[derive(Serialize)]
struct Left {
    text: String,
    is_over: bool,
}

fn day(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::Day, &ZONE)
}

/// `name`, with a date where it says `place`.
fn dated(name: &str, place: &str, date: &DateTime<Utc>) -> DatedText {
    DatedText::said(&text(name).replace(place, "{date}"), day(date))
}

fn dates(starts: Option<&DateTime<Utc>>, ends: Option<&DateTime<Utc>>) -> Vec<DatedText> {
    match (starts, ends) {
        (Some(starts), Some(ends)) => {
            let sentence = text("clan_public_season_range");
            let (start, end) = sentence.split_once("{end}").unwrap_or((&sentence, ""));
            vec![
                DatedText::said(&start.replace("{start}", "{date}"), day(starts)),
                DatedText::said(&format!("{{date}}{end}"), day(ends)),
            ]
        }
        (Some(starts), None) => vec![dated("clan_public_season_from", "{start}", starts)],
        (None, Some(ends)) => vec![dated("clan_public_season_until", "{end}", ends)],
        (None, None) => Vec::new(),
    }
}

fn left(starts: Option<&DateTime<Utc>>, ends: Option<&DateTime<Utc>>) -> Option<Left> {
    let now = Utc::now();
    let going = |text| {
        Some(Left {
            text,
            is_over: false,
        })
    };
    if let Some(starts) = starts.filter(|starts| **starts > now) {
        // A day begun counts whole.
        let days = (*starts - now).num_minutes() / MINUTES_PER_DAY + 1;
        return going(text_with(
            "clan_public_season_starts_in",
            &[("n", &days.to_string())],
        ));
    }
    let minutes = (*ends? - now).num_minutes();
    if minutes <= 0 {
        return Some(Left {
            text: text("clan_public_season_ended"),
            is_over: true,
        });
    }
    let days = minutes / MINUTES_PER_DAY;
    going(if days >= 1 {
        text_with("clan_public_season_days_left", &[("n", &days.to_string())])
    } else {
        text_with(
            "clan_public_season_hours_left",
            &[
                ("h", &(minutes / 60).to_string()),
                ("min", &(minutes % 60).to_string()),
            ],
        )
    })
}

impl Season {
    /// `None` for a season without a date.
    pub fn of(clans: &Clans) -> Option<Self> {
        let starts = clans.clan_season_starts_at.as_ref();
        let ends = clans.clan_season_ends_at.as_ref();
        (starts.is_some() || ends.is_some()).then(|| Self {
            dates: dates(starts, ends),
            left: left(starts, ends),
        })
    }
}
