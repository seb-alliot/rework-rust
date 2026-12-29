//! A moment as the bot writes it in a message or a notification, on the clock of a zone.
use runique::chrono::{Datelike, NaiveDateTime, TimeZone};
use runique::chrono_tz::Tz;

const DAYS: [[&str; 7]; 2] = [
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

/// `21/12/2026 14:05`, or `12/21/26, 2:05 PM`. `lang`: `fr`, or English.
pub fn short(moment: NaiveDateTime, zone: Tz, lang: &str) -> String {
    let format = if lang == "fr" {
        "%d/%m/%Y %H:%M"
    } else {
        "%-m/%-d/%y, %-I:%M %p"
    };
    let moment = zone.from_utc_datetime(&moment);
    moment.format(format).to_string()
}

/// `lundi 21 décembre 2026 à 14:05`, or `Monday, 21 December 2026 at 14:05`.
pub fn full(moment: NaiveDateTime, zone: Tz, lang: &str) -> String {
    let moment = zone.from_utc_datetime(&moment);
    let (names, comma, at) = if lang == "fr" {
        (0, "", "à")
    } else {
        (1, ",", "at")
    };
    let weekday = DAYS[names][moment.weekday().num_days_from_monday() as usize];
    let month = MONTHS[names][moment.month0() as usize];
    let time = moment.format("%H:%M");
    format!(
        "{weekday}{comma} {} {month} {} {at} {time}",
        moment.day(),
        moment.year()
    )
}
