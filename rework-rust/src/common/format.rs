//! Writing and reading values as the dashboard does.
use chrono::SecondsFormat;
use runique::prelude::{DateTime, Utc, serde_json::Value};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// `2026-12-20T18:30:00.000Z`, as a browser writes dates.
pub fn iso_date(date: &DateTime<Utc>) -> String {
    date.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Sorts names as a reader expects: symbols, then digits, then letters without
/// their case or accents.
pub fn name_sort_key(name: &str) -> Vec<(u8, char)> {
    name.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .map(|c| {
            let class = match c {
                _ if c.is_alphabetic() => 2,
                _ if c.is_numeric() => 1,
                _ => 0,
            };
            (class, c)
        })
        .collect()
}

/// The texts of a JSON list, without its other values.
pub fn strings_in(list: &Value) -> impl Iterator<Item = &str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// The identifier in what the dashboard sends: alone, or in a mention such as
/// `<#123>`.
pub fn discord_id_in(text: &str) -> Option<String> {
    let id: String = text.chars().filter(char::is_ascii_digit).collect();
    is_discord_id(&id).then_some(id)
}

pub fn is_discord_id(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}
