//! The values of a JSON body, read as the bot reads them: a number may come as
//! text, and one out of its limits is brought back within them.
use std::ops::RangeInclusive;

use runique::prelude::{DateTime, NaiveDate, NaiveDateTime, serde_json::Value};

/// A number, sent as such or as text. As in JavaScript, `null` and an empty
/// text are 0; `None` for what isn't a number, or wasn't sent.
pub fn number(value: Option<&Value>) -> Option<f64> {
    let number = match value? {
        Value::Null => 0.0,
        Value::Bool(value) => f64::from(u8::from(*value)),
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => return number_in(text),
        Value::Array(_) | Value::Object(_) => return None,
    };
    number.is_finite().then_some(number)
}

/// The number written in `text`, 0 for an empty one.
pub fn number_in(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return Some(0.0);
    }
    text.parse().ok().filter(|number: &f64| number.is_finite())
}

/// A whole number brought back within `limits`, `usual` when there is none.
pub fn clamped(value: Option<&Value>, limits: RangeInclusive<i32>, usual: i32) -> i32 {
    number(value).map_or(usual, |number| {
        number
            .trunc()
            .clamp(f64::from(*limits.start()), f64::from(*limits.end())) as i32
    })
}

/// A whole number of at least the start of `limits`, brought back to their end.
pub fn at_least(value: Option<&Value>, limits: RangeInclusive<i32>) -> Option<i32> {
    number(value)
        .filter(|number| *number >= f64::from(*limits.start()))
        .map(|number| number.trunc().min(f64::from(*limits.end())) as i32)
}

/// A whole number within `limits`, sent as a number: neither text nor brought
/// back within them.
pub fn whole_in(sent: &Value, limits: &RangeInclusive<i32>) -> Option<i32> {
    let number = sent.as_f64().filter(|number| number.fract() == 0.0)?;
    let limits = f64::from(*limits.start())..=f64::from(*limits.end());
    limits.contains(&number).then_some(number as i32)
}

/// Whether `value` counts as true in JavaScript: the bot reads some switches
/// that way.
pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// A text without the spaces around it, empty when there is none.
pub fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default().trim()
}

/// The whole number `text` starts with, as JavaScript's `parseInt` reads it:
/// `12abc` is twelve, and what starts with no digit is no number.
pub fn leading_number(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let (is_negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    if end == 0 {
        return None;
    }
    // Too long for a number: far beyond what is kept anyway.
    let number = digits[..end].parse::<i64>().unwrap_or(i64::MAX);
    Some(if is_negative { -number } else { number })
}

/// The length of `text` as a browser counts it, in UTF-16 units.
pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text` cut to its first `longest` UTF-16 units, never inside a character.
pub fn cut_text(text: &str, longest: usize) -> &str {
    let mut length = 0;
    let end = text.char_indices().find(|(_, character)| {
        length += character.len_utf16();
        length > longest
    });
    end.map_or(text, |(at, _)| &text[..at])
}

/// A date in UTC, from a text or from milliseconds; `None` for anything else.
pub fn date(value: &Value) -> Option<NaiveDateTime> {
    if let Some(milliseconds) = value.as_f64() {
        return DateTime::from_timestamp_millis(milliseconds as i64).map(|date| date.naive_utc());
    }
    date_in(value.as_str()?)
}

/// The days JavaScript reads besides the ISO ones. `03/04/2026` isn't among
/// them: it is the 4th of March there, the 3rd of April for a French reader.
const WRITTEN_DAYS: [&str; 5] = [
    "%Y/%m/%d",
    "%B %d %Y",
    "%B %d, %Y",
    "%d %B %Y",
    "%a %B %d %Y",
];

/// A date in UTC written in `text`; `None` when it isn't one.
pub fn date_in(text: &str) -> Option<NaiveDateTime> {
    let date = DateTime::parse_from_rfc3339(text).or_else(|_| DateTime::parse_from_rfc2822(text));
    if let Ok(date) = date {
        return Some(date.naive_utc());
    }
    [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%d %H:%M",
    ]
    .into_iter()
    .find_map(|form| NaiveDateTime::parse_from_str(text, form).ok())
    .or_else(|| {
        // A year or a month alone is its first day.
        let day = match text.len() {
            4 => format!("{text}-01-01"),
            7 => format!("{text}-01"),
            _ => text.to_string(),
        };
        ["%Y-%m-%d"]
            .into_iter()
            .chain(WRITTEN_DAYS)
            .find_map(|form| NaiveDate::parse_from_str(&day, form).ok())?
            .and_hms_opt(0, 0, 0)
    })
}

/// `text` in `longest` UTF-16 units at most, three dots saying it was cut.
pub fn shortened(text: &str, longest: usize) -> String {
    if length(text) <= longest {
        text.to_string()
    } else {
        format!("{}...", cut_text(text, longest - 3))
    }
}

/// What may be kept empty as well as absent.
pub trait Filled {
    /// `None` when nothing is written.
    fn filled(&self) -> Option<&str>;
}

impl Filled for Option<String> {
    fn filled(&self) -> Option<&str> {
        self.as_deref().filled()
    }
}

impl<'a> FilledText<'a> for Option<&'a str> {
    fn filled(self) -> Option<&'a str> {
        self.filter(|text| !text.is_empty())
    }
}

/// [`Filled`], for a text already borrowed.
pub trait FilledText<'a> {
    fn filled(self) -> Option<&'a str>;
}
