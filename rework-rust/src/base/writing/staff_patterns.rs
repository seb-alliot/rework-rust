//! The regular expressions a server's staff writes, ready to be tried. They are written for
//! JavaScript: each is written again for the engine of Rust, which reads some signs
//! otherwise and never goes back over a text (`safeRegex.ts`).
use runique::regex::{Regex, RegexBuilder};

use super::{
    pattern_translation::{NO_WORD_EDGE, Translated, WORD_EDGE, translated},
    patterns::{is_readable, is_unsafe},
    sent_values::{cut_text, length},
};

/// The edges of a word, for the engine that looks around: it doesn't know [`WORD_EDGE`].
const WORD_EDGE_AROUND: &str =
    "(?:(?<=[0-9A-Za-z_])(?![0-9A-Za-z_])|(?<![0-9A-Za-z_])(?=[0-9A-Za-z_]))";
const NO_WORD_EDGE_AROUND: &str =
    "(?:(?<=[0-9A-Za-z_])(?=[0-9A-Za-z_])|(?<![0-9A-Za-z_])(?![0-9A-Za-z_]))";

/// A pattern that tells no small letter from a capital.
pub enum Pattern {
    Plain(Regex),
    /// It looks at what is before or after a place: its engine goes back over the text,
    /// and gives up after a million times.
    LooksAround(fancy_regex::Regex),
}

impl Pattern {
    /// `pattern`, ready to be tried; `None` when it is refused, or past `longest`.
    pub fn read(pattern: &str, longest: usize) -> Option<Self> {
        if length(pattern) > longest || is_unsafe(pattern) || !is_readable(pattern) {
            return None;
        }
        let Translated {
            written,
            looks_around,
        } = translated(pattern)?;
        if !looks_around {
            let plain = RegexBuilder::new(&written).case_insensitive(true).build();
            return plain.ok().map(Self::Plain);
        }
        let written = written
            .replace(WORD_EDGE, WORD_EDGE_AROUND)
            .replace(NO_WORD_EDGE, NO_WORD_EDGE_AROUND);
        let looking = fancy_regex::RegexBuilder::new(&written)
            .case_insensitive(true)
            .build();
        looking.ok().map(Self::LooksAround)
    }

    /// Whether it is found in the first `longest` signs of `text`.
    pub fn is_found(&self, text: &str, longest: usize) -> bool {
        let text = cut_text(text, longest);
        match self {
            Self::Plain(plain) => plain.is_match(text),
            // An error is a text it gave up on.
            Self::LooksAround(looking) => looking.is_match(text).unwrap_or(false),
        }
    }

    /// What its first group holds in the first `longest` signs of `text`, all it found when
    /// it has none there; `None` when it isn't found.
    pub fn first_group<'t>(&self, text: &'t str, longest: usize) -> Option<&'t str> {
        let text = cut_text(text, longest);
        match self {
            Self::Plain(plain) => {
                let found = plain.captures(text)?;
                let part = found.get(1).or_else(|| found.get(0))?;
                Some(part.as_str())
            }
            Self::LooksAround(looking) => {
                let found = looking.captures(text).ok().flatten()?;
                let part = found.get(1).or_else(|| found.get(0))?;
                Some(part.as_str())
            }
        }
    }
}
