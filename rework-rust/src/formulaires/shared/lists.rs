//! The lists the pages send as JSON. `cleaned::<Vec<String>>` refuses one that
//! holds anything but texts, where the routes sort it.
use runique::prelude::serde_json::{self, Value};

use crate::common::format::{is_discord_id, strings_in};

/// The texts of the list `sent`, without its other values. None for what isn't
/// a list.
pub fn texts_in(sent: &str) -> Vec<String> {
    let sent: Value = serde_json::from_str(sent).unwrap_or_default();
    strings_in(&sent).map(str::to_string).collect()
}

/// The texts of a list that `is_kept` accepts, each once and as sent; `None`
/// when it isn't a list.
pub fn texts_kept_in(sent: &str, is_kept: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let sent: Vec<Value> = serde_json::from_str(sent).ok()?;
    let texts = sent.iter().filter_map(Value::as_str);
    let kept = texts.filter(|text| is_kept(text));
    Some(once_each(kept.map(str::to_string)))
}

/// `texts`, each once and in their order.
pub fn once_each(texts: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for text in texts {
        if !kept.contains(&text) {
            kept.push(text);
        }
    }
    kept
}

/// The Discord IDs of the list `sent`, each once, `most` at the most.
pub fn ids_in(sent: &str, most: usize) -> Vec<String> {
    let mut ids = texts_kept_in(sent, is_discord_id).unwrap_or_default();
    ids.truncate(most);
    ids
}
