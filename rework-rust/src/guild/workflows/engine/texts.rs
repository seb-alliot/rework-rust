//! The texts a graph composes and compares.
use runique::{
    prelude::{LazyLock, Regex},
    regex::Captures,
};

use crate::{effects::Inputs, values::as_text};

/// A place left in a text: `{slot0}`.
static PLACES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{([a-zA-Z0-9_]+)\}").expect("the pattern is valid"));

/// `template` with what comes in the port of each place: nothing at all rather than its
/// name when the port is empty. What isn't a place stays as written.
pub(super) fn filled(template: &str, inputs: &Inputs) -> String {
    let filled = PLACES.replace_all(template, |place: &Captures<'_>| {
        inputs
            .get(&place[1])
            .map_or_else(|| place[0].to_string(), as_text)
    });
    filled.into_owned()
}

/// Whatever the case; false for an empty search, as below.
pub(super) fn starts_with(text: &str, search: &str) -> bool {
    !search.is_empty() && text.to_lowercase().starts_with(&search.to_lowercase())
}

pub(super) fn contains(text: &str, search: &str, minds_case: bool) -> bool {
    if search.is_empty() {
        false
    } else if minds_case {
        text.contains(search)
    } else {
        text.to_lowercase().contains(&search.to_lowercase())
    }
}

pub(super) fn equals(one: &str, other: &str, minds_case: bool) -> bool {
    if minds_case {
        one == other
    } else {
        one.to_lowercase() == other.to_lowercase()
    }
}
