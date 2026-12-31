//! How much two texts look alike: a word added or a letter changed hardly shows.
// Bot: spam/normalize.ts, `similarity`.
use runique::prelude::HashSet;

/// In UTF-16 units: shorter texts look alike too easily.
const SHORTEST: usize = 6;

type Trigrams = HashSet<[u16; 3]>;

/// A text to compare with several others.
pub struct Compared<'a> {
    text: &'a str,
    trigrams: Option<Trigrams>,
}

impl<'a> Compared<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            trigrams: trigrams_of(text),
        }
    }

    /// From 0 to 1: the part of their trigrams the two texts share.
    pub fn likeness(&self, other: &str) -> f64 {
        if self.text == other {
            return if other.is_empty() { 0.0 } else { 1.0 };
        }
        let Some(own) = &self.trigrams else {
            return 0.0;
        };
        let Some(others) = trigrams_of(other) else {
            return 0.0;
        };
        let shared = own.intersection(&others).count();
        let all = own.len() + others.len() - shared;
        shared as f64 / all as f64
    }
}

/// Counted in UTF-16 units, as the bot always did; `None` for a text too short.
fn trigrams_of(text: &str) -> Option<Trigrams> {
    const SPACE: u16 = 0x20;

    let mut units = vec![SPACE, SPACE];
    units.extend(text.encode_utf16());
    if units.len() < SHORTEST + 2 {
        return None;
    }
    units.push(SPACE);
    let trigrams = units.windows(3).map(|part| [part[0], part[1], part[2]]);
    Some(trigrams.collect())
}
