//! What JavaScript counts as a space: a mark of Unicode apart, the same as Rust.

/// The same, as the class of a pattern.
pub const CLASS: &str = r"[\s\x{FEFF}&&[^\x{85}]]";

pub fn is_space(letter: char) -> bool {
    letter == '\u{feff}' || letter.is_whitespace() && letter != '\u{85}'
}

pub fn trimmed(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `text` without spaces around it, each run of them inside made a single one.
pub fn collapsed(text: &str) -> String {
    let words = text.split(is_space).filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}
