//! The regular expressions of the automatic answers. The staff writes them for
//! JavaScript: each is written again for the engine of Rust, which reads some signs
//! otherwise and never goes back over a text (`safeRegex.ts`).
use runique::regex::{Regex, RegexBuilder};

use super::pattern_translation::{NO_WORD_EDGE, Translated, WORD_EDGE, translated};
use crate::auto_response_writes::LONGEST_PATTERN;
use base_writing::{
    patterns::{is_readable, is_unsafe},
    sent_values::{cut_text, length},
};

/// How much of a text a pattern is tried on.
const LONGEST_TEXT: usize = 1000;

/// The edges of a word, for the engine that looks around: it doesn't know [`WORD_EDGE`].
const WORD_EDGE_AROUND: &str =
    "(?:(?<=[0-9A-Za-z_])(?![0-9A-Za-z_])|(?<![0-9A-Za-z_])(?=[0-9A-Za-z_]))";
const NO_WORD_EDGE_AROUND: &str =
    "(?:(?<=[0-9A-Za-z_])(?=[0-9A-Za-z_])|(?<![0-9A-Za-z_])(?![0-9A-Za-z_]))";

pub(super) enum Pattern {
    Plain(Regex),
    /// It looks at what is before or after a place: its engine goes back over the text,
    /// and gives up after a million times.
    LooksAround(fancy_regex::Regex),
}

/// `pattern`, ready to be tried; `None` when it is refused.
pub(super) fn read(pattern: &str) -> Option<Pattern> {
    if length(pattern) > LONGEST_PATTERN || is_unsafe(pattern) || !is_readable(pattern) {
        return None;
    }
    let Translated {
        written,
        looks_around,
    } = translated(pattern)?;
    if !looks_around {
        let plain = RegexBuilder::new(&written).case_insensitive(true).build();
        return plain.ok().map(Pattern::Plain);
    }
    let written = written
        .replace(WORD_EDGE, WORD_EDGE_AROUND)
        .replace(NO_WORD_EDGE, NO_WORD_EDGE_AROUND);
    let looking = fancy_regex::RegexBuilder::new(&written)
        .case_insensitive(true)
        .build();
    looking.ok().map(Pattern::LooksAround)
}

pub(super) fn is_found(pattern: &Pattern, text: &str) -> bool {
    let text = cut_text(text, LONGEST_TEXT);
    match pattern {
        Pattern::Plain(plain) => plain.is_match(text),
        // An error is a text it gave up on.
        Pattern::LooksAround(looking) => looking.is_match(text).unwrap_or(false),
    }
}
