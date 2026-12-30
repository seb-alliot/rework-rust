//! Finding in a message all that a rule of Discord refuses. Discord only tells the first
//! passage, and what a webhook posts escapes its AutoMod: nothing may be left.
// Bot: censorship.ts, `keywordToRegex`, `findKeywordRanges`, `findLiteralRanges`.
use fancy_regex::{Regex, escape};
use runique::prelude::tracing;

use super::masks::{Kind, Span};

/// The words of a rule, with the meaning Discord gives them: `chat` is the whole word,
/// `chat*` starts one, `*chat` ends one, `*chat*` is anywhere.
pub struct Words(Vec<Regex>);

impl Words {
    pub fn of<T: AsRef<str>>(words: impl IntoIterator<Item = T>) -> Self {
        let words = words.into_iter();
        Self(words.filter_map(|word| as_pattern(word.as_ref())).collect())
    }

    fn find_in(&self, text: &str) -> bool {
        self.0
            .iter()
            .any(|word| word.is_match(text).unwrap_or(false))
    }

    /// Each passage one of them finds, but those `allowed` finds something in.
    pub fn spans_in(&self, content: &str, allowed: &Self, kind: Kind) -> Vec<Span> {
        let found = self.0.iter().flat_map(|word| spans(word, content, kind));
        found
            .filter(|span| !allowed.find_in(&content[span.start..span.end]))
            .collect()
    }
}

/// Each time `passage` is in the message, in capitals or not.
pub fn spans_of(passage: &str, content: &str, kind: Kind) -> Vec<Span> {
    let passage = passage.trim();
    if passage.is_empty() {
        return Vec::new();
    }
    let passage = compiled(&format!("(?i){}", escape(passage)));
    passage.map_or_else(Vec::new, |passage| spans(&passage, content, kind))
}

fn spans(pattern: &Regex, content: &str, kind: Kind) -> Vec<Span> {
    let found = pattern.find_iter(content).map_while(|found| {
        found
            .inspect_err(|error| tracing::error!(%error, "message à censurer mal parcouru"))
            .ok()
    });
    let found = found.filter(|found| found.start() < found.end());
    found
        .map(|found| Span {
            start: found.start(),
            end: found.end(),
            kind,
        })
        .collect()
}

fn as_pattern(word: &str) -> Option<Regex> {
    let word = word.trim();
    let core = word.trim_matches('*');
    if core.is_empty() {
        return None;
    }
    let start = if word.starts_with('*') {
        r"\S*"
    } else {
        r"(?<![\p{L}\p{N}])"
    };
    let end = if word.ends_with('*') {
        r"\S*"
    } else {
        r"(?![\p{L}\p{N}])"
    };
    compiled(&format!("(?i){start}{}{end}", escape(core)))
}

fn compiled(pattern: &str) -> Option<Regex> {
    Regex::new(pattern)
        .inspect_err(|error| tracing::warn!(%error, "mot du filtre inexploitable"))
        .ok()
}
