//! A list that is kept whole, as the bot answers it: the keys of its rows, and what is
//! done to one of them.
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
};

use runique::prelude::{serde_json::Value, *};

use super::{FIRST, NEW};
use base_web::response::Failure;
use tools::writing::translated_texts::text;

/// The keys of rows that have no id: a print of what they hold. Two rows that hold
/// the same are told apart by their order, and either stands for the other.
pub fn keys(rows: &[Value]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let keys = prints(rows).into_iter().map(|print| {
        let twins = seen.entry(print.clone()).or_default();
        let key = match *twins {
            0 => print,
            _ => format!("{print}-{twins}"),
        };
        *twins += 1;
        key
    });
    keys.collect()
}

pub(super) fn prints(rows: &[Value]) -> Vec<String> {
    let prints = rows.iter().map(|row| {
        let mut hasher = DefaultHasher::new();
        row.to_string().hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    });
    prints.collect()
}

/// The rows of `list`, none when it isn't one.
pub fn rows_in(list: &Value) -> Vec<Value> {
    list.as_array().cloned().unwrap_or_default()
}

/// Where the row `key` is among those whose keys are `keys`; `None` for a new one.
pub(super) fn place_of_row(keys: &[String], key: &str) -> Result<Option<usize>, Failure> {
    if key.starts_with(NEW) {
        return Ok(None);
    }
    match keys.iter().position(|each| each == key) {
        Some(at) => Ok(Some(at)),
        None => Err(row_changed_meanwhile()),
    }
}

/// Someone changed or removed the row meanwhile.
pub(super) fn row_changed_meanwhile() -> Failure {
    Failure::refused(StatusCode::CONFLICT, &text("api_err_tv_payload_invalid"))
}

/// The keys of rows that have an id.
pub(super) fn ids(rows: &[Value]) -> Vec<String> {
    let ids = rows.iter().map(|row| row["id"].as_str());
    ids.map(|id| id.unwrap_or_default().to_string()).collect()
}

/// Puts `row` in `rows`, at the place `at` or at the end, and tells where it is. What
/// was saved and that the form doesn't hold stays.
pub(super) fn put_row(rows: &mut Vec<Value>, at: Option<usize>, row: &Value) -> usize {
    let Some(at) = at else {
        rows.push(row.clone());
        return rows.len() - 1;
    };
    match (rows[at].as_object_mut(), row.as_object()) {
        (Some(saved), Some(sent)) => {
            saved.extend(
                sent.iter()
                    .map(|(name, value)| (name.clone(), value.clone())),
            );
        }
        _ => rows[at] = row.clone(),
    }
    at
}

/// Puts the new `row` where the page shows it, and tells where that is: `after` is the
/// key of the row before it, `FIRST` when it has none.
pub(super) fn insert(
    rows: &mut Vec<Value>,
    keys: &[String],
    after: Option<&str>,
    row: &Value,
) -> usize {
    let at = match after {
        Some(FIRST) => 0,
        // At the end, should someone have removed that one meanwhile.
        after => {
            let before = keys.iter().position(|key| Some(key.as_str()) == after);
            before.map_or(rows.len(), |before| before + 1)
        }
    };
    rows.insert(at, row.clone());
    at
}

/// `up`, `down` or `delete`; `false` for anything else.
pub(super) fn alter(rows: &mut Vec<Value>, at: usize, change: &str) -> bool {
    match change {
        "delete" => {
            rows.remove(at);
        }
        "up" if at > 0 => rows.swap(at, at - 1),
        "down" if at + 1 < rows.len() => rows.swap(at, at + 1),
        // Already the first or the last.
        "up" | "down" => {}
        _ => return false,
    }
    true
}

/// Does `change` to the row `key` of `rows`, whose keys are `keys`.
pub(super) fn alter_at(
    rows: &mut Vec<Value>,
    keys: &[String],
    key: &str,
    change: &str,
) -> Result<(), Failure> {
    let at = keys
        .iter()
        .position(|each| each == key)
        .ok_or_else(row_changed_meanwhile)?;
    if alter(rows, at, change) {
        Ok(())
    } else {
        Err(Failure::Refused(StatusCode::NOT_FOUND, Value::Null))
    }
}
