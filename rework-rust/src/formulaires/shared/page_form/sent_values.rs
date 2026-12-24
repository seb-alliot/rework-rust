//! The values sent, put where the route reads them.
use runique::{
    forms::fields::binary::decode_binary,
    prelude::{
        serde_json::{self, Map, Value, json},
        *,
    },
};

use super::{Field, List, SHOWN, Sent, line_start, picture_file, shown_fields::held};
use crate::settings_parts::{ON, field_text};

pub(super) fn put_form_fields(
    body: &mut Map<String, Value>,
    form: &Forms,
    sent: &StrMap,
    before: &str,
    fields: &[Field],
) {
    let shown: Vec<&str> = field_text(form, SHOWN).split(',').map(str::trim).collect();
    for (name, kind) in fields {
        let full = format!("{before}{name}");
        let is_there = match kind {
            Sent::Toggle | Sent::Several => true,
            Sent::ToggleIfShown | Sent::SeveralIfShown => shown.contains(&full.as_str()),
            _ => sent.contains_key(&full),
        };
        if !is_there {
            continue;
        }
        let value = match kind {
            Sent::Picture => picture_in(form, &full),
            kind => value_of(held(form, &full), *kind),
        };
        if let Some(value) = value {
            put_value(body, name, value);
        }
    }
}

pub(super) fn put_lists(
    body: &mut Map<String, Value>,
    form: &Forms,
    sent: &StrMap,
    before: &str,
    lists: &[List],
) {
    for list in lists {
        let full = format!("{before}{}", list.name);
        if !sent.contains_key(&full) {
            continue;
        }
        let places = held(form, &full).split(',');
        let lines: Vec<Value> = places
            .filter_map(|place| place.trim().parse::<usize>().ok())
            .filter(|at| *at < list.most)
            .map(|at| {
                let start = line_start(before, list.name, at);
                let mut line = Map::new();
                put_form_fields(&mut line, form, sent, &start, list.fields);
                put_lists(&mut line, form, sent, &start, list.lists);
                Value::Object(line)
            })
            .collect();
        put_value(body, list.name, json!(lines));
    }
}

/// As a browser writes a file it read. `None` when the file isn't there.
fn picture_in(form: &Forms, name: &str) -> Option<Value> {
    let Some(kind) = serde_json::from_str::<Option<String>>(held(form, name)).ok()? else {
        return Some(Value::Null);
    };
    // Runique already wrote the file in base64.
    let content = field_text(form, &picture_file(name));
    (!content.is_empty()).then(|| json!(format!("data:{kind};base64,{content}")))
}

fn json_in(file: &str) -> Option<Value> {
    let content = decode_binary(file)?;
    let content = String::from_utf8_lossy(&content);
    serde_json::from_str(content.trim_start_matches('\u{feff}')).ok()
}

/// `None` for what is left out.
fn value_of(written: &str, sent: Sent) -> Option<Value> {
    Some(match sent {
        Sent::Words => json!(written),
        Sent::WordsOrNull => json!(Some(written).filter(|words| !words.is_empty())),
        Sent::WordsIfAny if written.is_empty() => return None,
        Sent::WordsIfAny => json!(written),
        Sent::Number => number_in(written, |number| number),
        Sent::NumberIfAny if written.is_empty() => return None,
        Sent::NumberIfAny => number_in(written, |number| number),
        Sent::Percent => number_in(written, |number| number / 100.0),
        Sent::Times(times) => number_in(written, |number| number * times as f64),
        Sent::Toggle | Sent::ToggleIfShown => json!(written == ON),
        Sent::Several | Sent::SeveralIfShown => {
            let values = written.split(',').map(str::trim);
            json!(values.filter(|value| !value.is_empty()).collect::<Vec<_>>())
        }
        Sent::Lines => {
            let lines = written.lines().map(str::trim);
            json!(lines.filter(|line| !line.is_empty()).collect::<Vec<_>>())
        }
        Sent::Json => serde_json::from_str(written).ok()?,
        Sent::JsonFile => json_in(written)?,
        // Two fields hold it: `picture_in`.
        Sent::Picture => return None,
    })
}

/// A whole number stays one: a column of integers takes no other. `null` for what
/// isn't a number: the route says why it refuses it.
fn number_in(written: &str, change: impl Fn(f64) -> f64) -> Value {
    let Ok(number) = written.replace(',', ".").parse::<f64>() else {
        return Value::Null;
    };
    let number = change(number);
    if number.fract() == 0.0 && number.abs() < 1e15 {
        json!(number as i64)
    } else {
        json!(number)
    }
}

/// Puts `value` under `name`, whose dots lead inside other objects.
pub fn put_value(body: &mut Map<String, Value>, name: &str, value: Value) {
    let Some((part, rest)) = name.split_once('.') else {
        body.insert(name.to_string(), value);
        return;
    };
    let inner = body
        .entry(part)
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(inner) = inner {
        put_value(inner, rest, value);
    }
}
