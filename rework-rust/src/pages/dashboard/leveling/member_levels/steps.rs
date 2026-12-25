//! The names of the notches of the simple settings.

use tools::writing::translated_texts::text;

/// The five texts `{name}_1` to `{name}_5`.
pub fn names(name: &str) -> Vec<String> {
    (1..=5)
        .map(|step| text(&format!("{name}_{step}")))
        .collect()
}
