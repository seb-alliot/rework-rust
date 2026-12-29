//! The texts of the dashboard: `locales/{fr,en}/dashboard.json`, under the names
//! the Svelte dashboard gives them.
use std::fmt::Display;

use runique::chrono::NaiveDate;
use runique::chrono_tz::Tz;
use runique::{
    prelude::{DateTime, HashMap, Utc},
    translation::{current_lang, t},
};

use base_writing::format::grouped_number;

const MINUTES_PER_HOUR: i64 = 60;
const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;

/// The texts a template reads as they are: `{{ text.home_title }}`.
pub type Texts = HashMap<&'static str, String>;

pub fn texts(names: &[&'static str]) -> Texts {
    names.iter().map(|name| (*name, text(name))).collect()
}

pub fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

/// The text `name`, each `{key}` replaced by its value.
pub fn text_with(name: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(text(name), |said, (key, value)| filled(said, key, value))
}

/// `said`, each `{key}` in it replaced by `value`.
pub fn filled(mut said: String, key: &str, value: &str) -> String {
    let mut searched = 0;
    while let Some(found) = said[searched..].find('{') {
        let start = searched + found;
        let is_key = said[start + 1..]
            .strip_prefix(key)
            .is_some_and(|rest| rest.starts_with('}'));
        searched = if is_key {
            said.replace_range(start..start + key.len() + 2, value);
            start + value.len()
        } else {
            start + 1
        };
    }
    said
}

/// `label: value`, with the space French puts before the colon.
pub fn labeled(label: impl Display, value: impl Display) -> String {
    format!("{label}{} {value}", text("common_colon"))
}

/// `one` for a single thing, else `many` with its `{n}`.
pub fn counted(count: i64, one: &str, many: &str) -> String {
    if count == 1 {
        text(one)
    } else {
        text_with(many, &[("n", &number(count))])
    }
}

pub fn number(value: i64) -> String {
    grouped_number(value, current_lang().code())
}

/// `+12` or `-3`.
pub fn signed(value: i64) -> String {
    format!("{}{}", if value > 0 { "+" } else { "" }, number(value))
}

/// `value` with at most `digits` decimals: `1 234,5` or `1,234.5`.
pub fn decimal(value: f64, digits: usize) -> String {
    let written = format!("{:.digits$}", value.abs());
    let (whole, fraction) = written.split_once('.').unwrap_or((&written, ""));
    let fraction = fraction.trim_end_matches('0');
    let mark = if current_lang().code() == "fr" {
        ','
    } else {
        '.'
    };
    let whole = number(whole.parse().unwrap_or_default());
    let is_zero = whole == "0" && fraction.is_empty();
    let sign = if value < 0.0 && !is_zero { "-" } else { "" };
    if fraction.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}{mark}{fraction}")
    }
}

/// `12,5 %`, of a `value` already out of 100.
pub fn percent(value: f64, digits: usize) -> String {
    text_with("percent", &[("n", &decimal(value, digits))])
}

/// `+1,2 pts`, or `=`: how much a measure moved, in the unit whose text is
/// `unit` and takes the number as `key`.
pub fn change_in(delta: f64, unit: &str, key: &str) -> String {
    let written = decimal(delta.abs(), 1);
    if written == "0" {
        return "=".to_string();
    }
    let sign = if delta > 0.0 { '+' } else { '−' };
    text_with(unit, &[(key, &format!("{sign}{written}"))])
}

/// `45 min`, then `3 h`.
pub fn about_minutes(minutes: f64) -> String {
    let (unit, count) = if minutes < MINUTES_PER_HOUR as f64 {
        ("anx_unit_minutes", minutes)
    } else {
        ("anx_unit_hours", minutes / MINUTES_PER_HOUR as f64)
    };
    text_with(unit, &[("count", &number(count.round() as i64))])
}

/// `40 s`, `12 min`, `3 h 05` or `3 h`, as Analytics writes a delay.
pub fn duration(seconds: f64) -> String {
    let seconds = seconds.round().max(0.0) as i64;
    if seconds < 60 {
        return text_with("anx_unit_seconds", &[("count", &number(seconds))]);
    }
    if seconds < 3600 {
        let minutes = (seconds as f64 / 60.0).round() as i64;
        return text_with("anx_unit_minutes", &[("count", &number(minutes))]);
    }
    let hours = seconds / 3600;
    let minutes = ((seconds % 3600) as f64 / 60.0).round() as i64;
    if minutes > 0 {
        text_with(
            "anx_unit_hours_minutes",
            &[
                ("hours", &number(hours)),
                ("minutes", &format!("{minutes:02}")),
            ],
        )
    } else {
        text_with("anx_unit_hours", &[("count", &number(hours))])
    }
}

/// `2026-12-21` as `21/12`, or `12/21` in English.
pub fn short_day(key: &str) -> String {
    let form = if current_lang().code() == "fr" {
        "%d/%m"
    } else {
        "%m/%d"
    };
    NaiveDate::parse_from_str(key, "%Y-%m-%d")
        .map_or_else(|_| key.to_string(), |date| date.format(form).to_string())
}

/// `21/12/2026`, or `Dec 21, 2026`, where the server is.
pub fn day(date: &DateTime<Utc>, zone: &Tz) -> String {
    in_language(date, zone, "%d/%m/%Y", "%b %-d, %Y")
}

/// `21/12 18:30`, or `Dec 21, 18:30`.
pub fn day_and_time(date: &DateTime<Utc>, zone: &Tz) -> String {
    in_language(date, zone, "%d/%m %H:%M", "%b %-d, %H:%M")
}

/// `21/12/2026 18:30`, or `Dec 21, 2026, 18:30`.
pub fn date_and_time(date: &DateTime<Utc>, zone: &Tz) -> String {
    in_language(date, zone, "%d/%m/%Y %H:%M", "%b %-d, %Y, %H:%M")
}

fn in_language(date: &DateTime<Utc>, zone: &Tz, french: &str, english: &str) -> String {
    let form = if current_lang().code() == "fr" {
        french
    } else {
        english
    };
    date.with_timezone(zone).format(form).to_string()
}

/// `5 min ago`.
pub fn ago(date: &DateTime<Utc>) -> String {
    text_with("date_ago", &[("age", &distance_to(date))])
}

/// How long ago `date` was, or how soon it comes: `5 min`, `3 h`, `2 j`.
pub fn distance_to(date: &DateTime<Utc>) -> String {
    let minutes = (Utc::now() - date).num_minutes().abs();
    let (name, value) = if minutes < MINUTES_PER_HOUR {
        ("age_minutes", minutes.max(1))
    } else if minutes < MINUTES_PER_DAY {
        ("age_hours", minutes / MINUTES_PER_HOUR)
    } else {
        ("age_days", minutes / MINUTES_PER_DAY)
    };
    text_with(name, &[("n", &value.to_string())])
}

/// `text` without the emojis of a server (`<:name:id>`), where no image fits.
pub fn without_custom_emoji(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let (before, tag) = rest.split_at(start);
        kept.push_str(before);
        let end = tag.find('>').filter(|end| is_custom_emoji(&tag[1..*end]));
        rest = match end {
            Some(end) => &tag[end + 1..],
            None => {
                kept.push('<');
                &tag[1..]
            }
        };
    }
    kept.push_str(rest);
    kept.trim().to_string()
}

/// Whether `tag` is `:name:id`, or `a:name:id` for an animated one.
fn is_custom_emoji(tag: &str) -> bool {
    let mut parts = tag.split(':');
    matches!(parts.next(), Some("" | "a"))
        && parts.next().is_some_and(|name| !name.is_empty())
        && parts
            .next()
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
        && parts.next().is_none()
}
