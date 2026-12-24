//! The address a server gives its ticket form.

/// The names an address of Kotbo's own could take.
const RESERVED_NAMES: [&str; 13] = [
    "kotbo",
    "admin",
    "api",
    "www",
    "dashboard",
    "support",
    "help",
    "aide",
    "login",
    "static",
    "assets",
    "discord",
    "staff-kotbo",
];

/// Lower-case words, separated by one dash.
pub fn is_address(text: &str) -> bool {
    let is_word = |word: &str| {
        let mut letters = word.bytes();
        !word.is_empty() && letters.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    // One of digits would be taken for a Discord identifier.
    let is_number = text.bytes().all(|byte| byte.is_ascii_digit());
    (3..=40).contains(&text.len())
        && text.split('-').all(is_word)
        && !is_number
        && !RESERVED_NAMES.contains(&text)
}
