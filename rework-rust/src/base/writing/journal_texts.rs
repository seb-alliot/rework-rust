//! What the journal of a server says, in the visitor's language. The database
//! keeps what the bot and the dashboard write in it, in French: the filters and
//! the bot compare it. It is recognized here, in `locales/fr/journal.json`, and
//! what isn't there stays as it is.
use std::{cmp::Reverse, collections::BTreeMap, sync::LazyLock};

use runique::{
    prelude::{HashMap, serde_json},
    translation::{t, tf},
};

const VALUE: &str = "{}";

struct Known {
    /// The keys of the sentences without a value, by their French text.
    whole: HashMap<String, String>,
    /// Those around values, cut at each, the most precise first.
    around_values: Vec<(Vec<String>, String)>,
}

static KNOWN: LazyLock<Known> = LazyLock::new(|| {
    let french = include_str!("../../../locales/fr/journal.json");
    let french: BTreeMap<String, String> = serde_json::from_str(french).unwrap_or_default();
    let (around_values, whole): (Vec<_>, Vec<_>) = french
        .into_iter()
        .map(|(name, sentence)| (sentence, format!("journal.{name}")))
        .partition(|(sentence, _)| sentence.contains(VALUE));
    let mut around_values: Vec<(Vec<String>, String)> = around_values
        .into_iter()
        .map(|(sentence, key)| (sentence.split(VALUE).map(str::to_string).collect(), key))
        .collect();
    around_values.sort_by_key(|(parts, _)| Reverse(parts.concat().len()));
    Known {
        whole: whole.into_iter().collect(),
        around_values,
    }
});

/// An action, a module or a kind of the journal, to show.
pub fn translated(written: &str) -> String {
    if let Some(key) = KNOWN.whole.get(written) {
        return t(key).into_owned();
    }
    let around_values = KNOWN.around_values.iter().find_map(|(parts, key)| {
        let values = values_between(parts, written)?;
        // `<action> MCP` holds an action; the others a name, kept as it is.
        Some(if parts.first().is_some_and(String::is_empty) {
            let actions: Vec<String> = values.into_iter().map(translated).collect();
            tf(key, &actions)
        } else {
            tf(key, &values)
        })
    });
    around_values.unwrap_or_else(|| written.to_string())
}

/// What `written` holds between each of `parts`; `None` when it isn't made of
/// them, or holds nothing there.
fn values_between<'a>(parts: &[String], written: &'a str) -> Option<Vec<&'a str>> {
    let (first, others) = parts.split_first()?;
    let (last, middle) = others.split_last()?;
    let mut rest = written.strip_prefix(first.as_str())?;
    rest = rest.strip_suffix(last.as_str())?;
    let mut values = Vec::with_capacity(others.len());
    for part in middle {
        let (value, after) = rest.split_once(part.as_str())?;
        values.push(value);
        rest = after;
    }
    values.push(rest);
    values
        .iter()
        .all(|value| !value.is_empty())
        .then_some(values)
}
