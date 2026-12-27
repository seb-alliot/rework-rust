//! The identifiers the bot writes without a mention: those of Discord get a name,
//! those of the database are left out.
use super::Names;

fn is_word(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || letter == '_'
}

fn is_discord_id(word: &str) -> bool {
    (17..=20).contains(&word.len()) && word.bytes().all(|byte| byte.is_ascii_digit())
}

/// A cuid: nobody can read it, and the action already says what it is about.
fn is_database_id(word: &str) -> bool {
    word.len() == 25
        && word.starts_with('c')
        && word.bytes().any(|byte| byte.is_ascii_digit())
        && word
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte.is_ascii_lowercase())
}

/// What of `text` looks like an identifier of Discord, mentioned or not.
pub fn ids_in(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !is_word(letter))
        .filter(|word| is_discord_id(word))
}

/// `text` with its bare identifiers named; one nobody knows stays as it is.
pub(super) fn named(text: &str, names: &Names) -> String {
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(is_word) {
        let (before, from) = rest.split_at(start);
        let end = from.find(|letter| !is_word(letter)).unwrap_or(from.len());
        let (word, after) = from.split_at(end);
        written.push_str(before);
        rest = after;
        // Within an address, or a mention that couldn't be read.
        let is_within = |signs: &[char]| before.ends_with(signs);
        if is_database_id(word) && !is_within(&['/', '=', '-']) {
            written.truncate(written.trim_end().len());
            continue;
        }
        let is_bare = is_discord_id(word)
            && !is_within(&['/', '=', '<', '@', '#', '&', '!', '-'])
            && !after.starts_with('>');
        match names.name_of(word).filter(|_| is_bare) {
            Some(name) => written.push_str(&name),
            None => written.push_str(word),
        }
    }
    written.push_str(rest);
    written
}

/// The `:` left before an identifier taken away goes with it.
pub(super) fn without_last_colon(text: &mut String) {
    if let Some(before) = text.trim_end().strip_suffix(':') {
        text.truncate(before.trim_end().len());
    }
}
