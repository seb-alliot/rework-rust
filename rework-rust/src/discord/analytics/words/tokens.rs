//! The words of a message that tell something of it.
use runique::prelude::{LazyLock, Regex};

use super::common_words::is_too_common;
use base_writing::sent_values::length;

const SHORTEST: usize = 3;
const LONGEST: usize = 24;

/// What isn't written by the member: code, addresses, mentions, emojis and dates. Taken out
/// one after the other, in this order. The spaces are those of JavaScript.
static NOT_WORDS: LazyLock<[Regex; 6]> = LazyLock::new(|| {
    [
        r"(?s:```.*?```)",
        r"`[^`]*`",
        r"https?://[\S\x{85}&&[^\x{FEFF}]]+",
        r"<a?:[0-9A-Za-z_]+:[0-9]+>",
        r"<[@#][!&]?[0-9]+>",
        r"<t:[0-9]+(?::[a-zA-Z])?>",
    ]
    .map(|pattern| Regex::new(pattern).expect("a valid pattern"))
});
static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{L}\p{N}']+").expect("a valid pattern"));

pub fn words_of(content: &str) -> Vec<String> {
    let mut content = content.to_lowercase();
    for pattern in NOT_WORDS.iter() {
        if pattern.is_match(&content) {
            content = pattern.replace_all(&content, " ").into_owned();
        }
    }
    let words = WORD.find_iter(&content);
    let words = words.map(|word| word.as_str().trim_matches('\''));
    words
        .filter(|word| is_telling(word))
        .map(str::to_string)
        .collect()
}

fn is_telling(word: &str) -> bool {
    (SHORTEST..=LONGEST).contains(&length(word))
        && !word.bytes().all(|byte| byte.is_ascii_digit())
        && !is_too_common(word)
}
