//! Writing and reading values as the dashboard does.
use runique::{
    chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat},
    prelude::serde_json::{Map, Value},
};
use serde::{Serialize, Serializer};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// A date of the database, in UTC, as a browser writes dates:
/// `2026-12-20T18:30:00.000Z`.
pub fn iso_date(date: &NaiveDateTime) -> String {
    date.and_utc().to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// A date of the database written by [`iso_date`] in an answer.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct IsoDate(pub NaiveDateTime);

impl Serialize for IsoDate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&iso_date(&self.0))
    }
}

/// When what a Discord identifier names was created: Discord writes it in there,
/// counting from the first second of 2015.
pub fn created_at_of_id(id: &str) -> Option<NaiveDateTime> {
    const DISCORD_STARTED_MS: i64 = 1_420_070_400_000;
    let id: u64 = id.parse().ok()?;
    let milliseconds = i64::try_from(id >> 22).ok()? + DISCORD_STARTED_MS;
    DateTime::from_timestamp_millis(milliseconds).map(|date| date.naive_utc())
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

/// `text` in lower case and without accents, to search in it.
pub fn without_accents(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// `text` as a part of an address, `longest` letters at most: lower case, no
/// accents, dashes between the words.
pub fn slug(text: &str, longest: usize) -> String {
    let mut slug = String::new();
    for letter in without_accents(text).chars() {
        if letter.is_ascii_alphanumeric() {
            slug.push(letter);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.truncate(longest);
    slug.trim_end_matches('-').to_string()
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

/// `1234567` as the language `lang` writes it: `1 234 567` or `1,234,567`.
pub fn grouped_number(number: i64, lang: &str) -> String {
    let separator = if lang == "fr" { '\u{202f}' } else { ',' };
    let digits = number.unsigned_abs().to_string();
    let mut written = String::with_capacity(digits.len() * 2);
    if number < 0 {
        written.push('-');
    }
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            written.push(separator);
        }
        written.push(digit);
    }
    written
}

/// Several JSON objects as one: a table too wide for a single `json!`.
pub fn merged<const PARTS: usize>(parts: [Value; PARTS]) -> Value {
    let mut whole = Map::new();
    for part in parts {
        if let Value::Object(part) = part {
            whole.extend(part);
        }
    }
    Value::Object(whole)
}

/// `number` in base 36, as the bot writes its short dates.
pub fn number_in_base_36(mut number: u64) -> String {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut digits = Vec::new();
    loop {
        digits.push(DIGITS[(number % 36) as usize]);
        number /= 36;
        if number == 0 {
            break;
        }
    }
    digits
        .iter()
        .rev()
        .map(|digit| char::from(*digit))
        .collect()
}

/// Whether `id` has the shape of the identifiers the bot gives its rows.
pub fn is_row_id(id: &str) -> bool {
    (20..=32).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

/// `#rrggbb`.
pub fn is_hex_color(text: &str) -> bool {
    text.len() == 7
        && text.starts_with('#')
        && text
            .bytes()
            .skip(1)
            .all(|letter| letter.is_ascii_hexdigit())
}

/// Whether `id`, read in a public address, can be one of a row: letters,
/// digits, `_` and `-`, 64 at most.
pub fn is_public_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == b'_' || letter == b'-')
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

/// What a browser takes for a space.
pub fn is_script_space(letter: char) -> bool {
    letter == '\u{feff}' || letter.is_whitespace() && letter != '\u{85}'
}

/// Whether it may be a Discord id, however old or long: [`is_discord_id`] is stricter.
pub fn is_loose_id(text: &str) -> bool {
    (5..=25).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The words of `text` alone: neither accents nor signs.
pub fn plain_words(text: &str) -> String {
    let text = without_accents(text);
    let words = text.split(|letter: char| !letter.is_ascii_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

/// `text` with a capital first.
pub fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The capital a name starts with, for who has no picture.
pub fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map_or_else(|| "?".to_string(), |first| first.to_uppercase().collect())
}

pub fn on_one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The letter of an answer: A for the first.
pub fn letter_of(place: usize) -> char {
    ('A'..='Z').nth(place).unwrap_or('?')
}

/// Each member as Discord shows a mention.
pub fn mentions(member_ids: &[String]) -> String {
    let mentions: Vec<String> = member_ids.iter().map(|id| format!("<@{id}>")).collect();
    mentions.join(", ")
}

/// A day as the tables keep it: `2026-12-31`.
pub fn day_key(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

/// The day [`day_key`] wrote.
pub fn day_of(key: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()
}

/// Rounded as a browser does: a half goes up.
pub fn rounded(number: f64) -> f64 {
    (number + 0.5).floor()
}
