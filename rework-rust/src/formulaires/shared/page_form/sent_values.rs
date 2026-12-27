//! The values sent, put where the route reads them.
use std::collections::{HashMap, HashSet};

use runique::{
    forms::fields::binary::decode_binary,
    prelude::{
        serde_json::{self, Map, Value, json},
        *,
    },
};

use super::{Field, List, SHOWN, Sent, line_start, picture_file};
use crate::settings_parts::{ON, field_text};

/// What a form sent, ready to be read field by field.
pub(super) struct SentForm<'a> {
    form: &'a Forms,
    sent: &'a StrMap,
    /// The boxes and the picks that are there, though maybe empty.
    shown: HashSet<&'a str>,
    /// What the fields kept under their column hold, by the name the page sends.
    renamed: HashMap<&'a str, &'a str>,
}

impl<'a> SentForm<'a> {
    pub(super) fn new(form: &'a Forms, sent: &'a StrMap) -> Self {
        let mut renamed = HashMap::new();
        for (column, field) in form.fields() {
            if field.name() != column {
                renamed
                    .entry(field.name())
                    .or_insert_with(|| field.value().trim());
            }
        }
        Self {
            form,
            sent,
            shown: field_text(form, SHOWN).split(',').map(str::trim).collect(),
            renamed,
        }
    }

    /// What the field sent as `name` holds.
    fn held(&self, name: &str) -> &'a str {
        match self.form.fields().get(name) {
            Some(field) => field.value().trim(),
            None => self.renamed.get(name).copied().unwrap_or_default(),
        }
    }

    pub(super) fn put_fields(&self, body: &mut Map<String, Value>, before: &str, fields: &[Field]) {
        for (name, kind) in fields {
            let full = format!("{before}{name}");
            let is_there = match kind {
                Sent::Toggle | Sent::Several => true,
                Sent::ToggleIfShown | Sent::SeveralIfShown => self.shown.contains(full.as_str()),
                _ => self.sent.contains_key(&full),
            };
            if !is_there {
                continue;
            }
            let value = match kind {
                Sent::Picture => self.picture_in(&full),
                kind => value_of(self.held(&full), *kind),
            };
            if let Some(value) = value {
                put_value(body, name, value);
            }
        }
    }

    pub(super) fn put_lists(&self, body: &mut Map<String, Value>, before: &str, lists: &[List]) {
        for list in lists {
            let full = format!("{before}{}", list.name);
            if !self.sent.contains_key(&full) {
                continue;
            }
            let places = self.held(&full).split(',');
            let lines: Vec<Value> = places
                .filter_map(|place| place.trim().parse::<usize>().ok())
                .filter(|at| *at < list.most)
                .map(|at| {
                    let start = line_start(before, list.name, at);
                    let mut line = Map::new();
                    self.put_fields(&mut line, &start, list.fields);
                    self.put_lists(&mut line, &start, list.lists);
                    Value::Object(line)
                })
                .collect();
            put_value(body, list.name, lines.into());
        }
    }

    /// As a browser writes a file it read. `None` when the file isn't there.
    fn picture_in(&self, name: &str) -> Option<Value> {
        let Some(kind) = serde_json::from_str::<Option<String>>(self.held(name)).ok()? else {
            return Some(Value::Null);
        };
        // Runique already wrote the file in base64.
        let content = field_text(self.form, &picture_file(name));
        (!content.is_empty()).then(|| format!("data:{kind};base64,{content}").into())
    }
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
