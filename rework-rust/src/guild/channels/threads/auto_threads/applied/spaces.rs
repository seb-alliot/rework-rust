//! What JavaScript counts as a space: a mark of Unicode apart, the same as Rust.

use base_writing::format::is_script_space;

/// The same, as the class of a pattern.
pub const CLASS: &str = r"[\s\x{FEFF}&&[^\x{85}]]";

pub fn trimmed(text: &str) -> &str {
    text.trim_matches(is_script_space)
}

/// `text` without spaces around it, each run of them inside made a single one.
pub fn collapsed(text: &str) -> String {
    let words = text.split(is_script_space).filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}
