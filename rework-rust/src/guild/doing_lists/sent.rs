//! What a request sends about a list, a step or a card, read as the bot reads
//! it.
use std::ops::RangeInclusive;

use runique::prelude::{
    NaiveDateTime, Utc,
    serde_json::{Value, json},
};

use crate::common::sent_values::{cut, date_in, text};

/// The modules whose elements a list may pin, one by one, once it is linked to
/// them (`DOING_LIST_MODULES` of `packages/contracts`).
pub const MODULES: [&str; 2] = ["suggestions", "tickets"];
/// A task of the planning is pinned in any list, linked or not.
pub const TASKS: &str = "tasks";
pub const PRIORITIES: [&str; 3] = ["LOW", "MEDIUM", "HIGH"];
pub const CARD_KINDS: [&str; 4] = ["TASK", "BUG", "STORY", "EPIC"];
/// Kept one way only: "is blocked by" is a `BLOCKS` read from the blocked card.
pub const LINK_KINDS: [&str; 3] = ["BLOCKS", "RELATES", "DUPLICATES"];

/// In UTF-16 units, as the others.
pub const LONGEST_NAME: usize = 80;
pub const LONGEST_TITLE: usize = 200;
const LONGEST_LABEL: usize = 30;
const MOST_LABELS: usize = 10;
const MOST_CHECKS: usize = 50;

/// A value that can't be read as what its field holds.
pub struct Unreadable;

/// A text really written, cut to `longest`; `None` for anything else.
pub fn written(value: Option<&Value>, longest: usize) -> Option<String> {
    let written = cut(text(value), longest);
    (!written.is_empty()).then(|| written.to_string())
}

/// The one of `known` that was sent.
pub fn one_of(value: Option<&Value>, known: &[&'static str]) -> Option<&'static str> {
    let sent = value?.as_str()?;
    known.iter().copied().find(|known| *known == sent)
}

/// The modules to link a list to, each once.
pub fn modules(value: Option<&Value>) -> Vec<String> {
    let mut modules: Vec<String> = Vec::new();
    for sent in listed(value) {
        let Some(module) = one_of(Some(sent), &MODULES) else {
            continue;
        };
        if !modules.iter().any(|kept| kept == module) {
            modules.push(module.to_string());
        }
    }
    modules
}

/// The labels of a card, each once.
pub fn labels(value: Option<&Value>) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for sent in listed(value) {
        let Some(label) = written(Some(sent), LONGEST_LABEL) else {
            continue;
        };
        if !labels.contains(&label) {
            labels.push(label);
        }
    }
    labels.truncate(MOST_LABELS);
    labels
}

/// The checklist of a card: `[{ id, text, done }]`. A line without an
/// identifier gets one.
pub fn checklist(value: Option<&Value>) -> Value {
    let made_at = base36(Utc::now().timestamp_millis().unsigned_abs());
    listed(value)
        .take(MOST_CHECKS)
        .enumerate()
        .filter_map(|(index, line)| {
            let line = line.as_object()?;
            let text = written(line.get("text"), LONGEST_TITLE)?;
            let id = written(line.get("id"), 40).unwrap_or_else(|| format!("c{made_at}{index}"));
            let done = line.get("done").and_then(Value::as_bool) == Some(true);
            Some(json!({ "id": id, "text": text, "done": done }))
        })
        .collect()
}

/// When a card is due; `None` for no date.
pub fn due_date(value: &Value) -> Result<Option<NaiveDateTime>, Unreadable> {
    if is_emptied(value) {
        return Ok(None);
    }
    let date = value.as_str().and_then(date_in);
    date.map(Some).ok_or(Unreadable)
}

/// The points a card is estimated at; `None` for no estimate.
pub fn estimate(value: &Value) -> Result<Option<i32>, Unreadable> {
    if is_emptied(value) {
        return Ok(None);
    }
    whole(value, 0..=999).map(Some).ok_or(Unreadable)
}

/// The most cards a step holds; `None` for no limit, which 0 asks for too.
pub fn step_limit(value: &Value) -> Result<Option<i32>, Unreadable> {
    if is_emptied(value) || whole(value, 0..=0).is_some() {
        return Ok(None);
    }
    whole(value, 1..=999).map(Some).ok_or(Unreadable)
}

/// A whole number sent as such; `None` for a text, even of digits.
pub fn whole_number(value: Option<&Value>) -> Option<i64> {
    let number = value?.as_f64()?;
    (number.fract() == 0.0).then_some(number as i64)
}

fn whole(value: &Value, limits: RangeInclusive<i32>) -> Option<i32> {
    let number = i32::try_from(whole_number(Some(value))?).ok()?;
    limits.contains(&number).then_some(number)
}

/// What a form sends to empty a field.
fn is_emptied(value: &Value) -> bool {
    value.is_null() || value.as_str() == Some("")
}

fn listed(value: Option<&Value>) -> impl Iterator<Item = &Value> {
    value.and_then(Value::as_array).into_iter().flatten()
}

fn base36(mut number: u64) -> String {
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
