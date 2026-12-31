//! The text AegisAI is given. It scores language: a mention, a custom emoji or an address
//! teach it nothing and spoil the score, so they are taken away, and nothing is sent when
//! no letter is left.
// Bot: aegisText.ts.
use runique::prelude::{LazyLock, Regex};

use base_security::crypto::sha256_hex;
use base_writing::sent_values::{cut_text, length};

/// Past it the model cuts the text and finds it milder: a long message is scored by
/// parts, and the worst one counts.
const LONGEST_PART: usize = 400;
const MOST_PARTS: usize = 4;

static NOT_LANGUAGE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"<(?:@[!&]?|#)[0-9]{17,20}>",
        r"|<a?:[A-Za-z0-9_]{2,32}:[0-9]{17,20}>",
        r"|<t:[0-9]+(?::[tTdDfFR])?>",
    ))
});
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\bhttps?://\S+"));
static LETTER: LazyLock<Regex> = LazyLock::new(|| pattern(r"\p{L}"));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the pattern is valid")
}

fn flat(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

/// What there is to score in `raw`, `None` for nothing.
pub fn prepare(raw: &str) -> Option<String> {
    let without_names = NOT_LANGUAGE.replace_all(raw, " ");
    let text = flat(&ADDRESS.replace_all(&without_names, " "));
    (length(&text) >= 2 && LETTER.is_match(&text)).then_some(text)
}

/// The parts of `text`, cut at its spaces; what comes after the last one isn't scored.
pub fn parts(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() && parts.len() < MOST_PARTS {
        if length(rest) <= LONGEST_PART {
            parts.push(rest);
            break;
        }
        let first = cut_text(rest, LONGEST_PART);
        // The space may be right after the last character allowed.
        let space = cut_text(rest, LONGEST_PART + 1).rfind(' ');
        let cut = space
            .filter(|at| length(rest.split_at(*at).0) >= LONGEST_PART / 2)
            .unwrap_or(first.len());
        let (part, left) = rest.split_at(cut);
        parts.push(part.trim());
        rest = left.trim();
    }
    parts.retain(|part| !part.is_empty());
    parts
}

/// The same for a text pasted again and again.
pub fn fingerprint(text: &str) -> String {
    sha256_hex(&text.to_lowercase())
}

/// What a detection keeps of `raw`: enough to judge it.
pub fn excerpt(raw: &str, longest: usize) -> String {
    let text = flat(raw);
    if length(&text) > longest {
        format!("{}…", cut_text(&text, longest - 1))
    } else {
        text
    }
}
