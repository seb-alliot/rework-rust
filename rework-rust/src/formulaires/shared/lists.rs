//! The lists the pages send as JSON. `cleaned::<Vec<String>>` refuses one that
//! holds anything but texts, where the routes sort it.
use runique::prelude::serde_json::{self, Value};

use base::common::writing::format::strings_in;

/// The texts of the list `sent`, without its other values. None for what isn't
/// a list.
pub fn texts_in(sent: &str) -> Vec<String> {
    let sent: Value = serde_json::from_str(sent).unwrap_or_default();
    strings_in(&sent).map(str::to_string).collect()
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
