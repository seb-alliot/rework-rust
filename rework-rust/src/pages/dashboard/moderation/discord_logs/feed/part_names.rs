//! The names of the parts of a period: a day, a week or a month.
use runique::chrono::{Datelike, NaiveDate, TimeDelta};
use runique::translation::current_lang;

use guild_discord_logs::journal::periods::{Part, Unit};
use tools::writing::{
    clock::{Clock, long_day, month_and_year, short_day, short_weekday},
    translated_texts::{text, text_with},
};

/// In French, a day and a month only have a capital at the start of a title.
fn within_a_sentence(name: String) -> String {
    if current_lang().code() == "fr" {
        name.to_lowercase()
    } else {
        name
    }
}

/// `lun. 21`
fn weekday_and_day(day: NaiveDate) -> String {
    within_a_sentence(format!("{} {}", short_weekday(day), day.day()))
}

/// Under its bar: `Auj.`, `lun. 21`, `21 déc.` or `décembre`.
pub fn label_of(part: &Part, unit: Unit, clock: &Clock) -> String {
    let day = clock.date(&part.from);
    match unit {
        Unit::Day if day == clock.today() => text("lgj_today_short"),
        Unit::Day => weekday_and_day(day),
        Unit::Week => short_day(day),
        Unit::Month => {
            let name = within_a_sentence(month_and_year(day));
            name.split(' ').next().unwrap_or_default().to_string()
        }
    }
}

/// Above its column: `lun. 21`, `21 déc.` or `déc.`.
pub fn heading_of(part: &Part, unit: Unit, clock: &Clock) -> String {
    let day = clock.date(&part.from);
    match unit {
        Unit::Day => weekday_and_day(day),
        Unit::Week => short_day(day),
        Unit::Month => short_day(day)
            .split(' ')
            .filter(|word| word.parse::<u32>().is_err())
            .collect(),
    }
}

/// In full: `lundi 21 décembre`, `Du 21 déc. au 27 déc.` or `décembre 2026`.
pub fn full_name_of(part: &Part, unit: Unit, clock: &Clock) -> String {
    let day = clock.date(&part.from);
    match unit {
        Unit::Day => within_a_sentence(long_day(day)),
        Unit::Week => {
            let last = clock.date(&(part.to - TimeDelta::seconds(1)));
            text_with(
                "lgj_week_of",
                &[("from", &short_day(day)), ("to", &short_day(last))],
            )
        }
        Unit::Month => within_a_sentence(month_and_year(day)),
    }
}
