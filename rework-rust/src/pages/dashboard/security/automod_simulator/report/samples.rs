//! The messages given as examples, with what the rule found in them.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::local_dates::LocalDate;

#[derive(Serialize)]
pub(super) struct ShownSample {
    pub(super) author: String,
    pub(super) avatar: String,
    pub(super) channel: String,
    pub(super) date: LocalDate,
    pub(super) is_deleted: bool,
    pub(super) detail: String,
    pub(super) hint: String,
    pub(super) href: String,
    pub(super) passages: Vec<Passage>,
    /// What to add to the allowed words for this message to pass; empty when the
    /// rule has none.
    pub(super) allowed: String,
    /// Said once it is added.
    pub(super) allowed_said: String,
}

#[derive(Serialize)]
pub(super) struct Passage {
    text: String,
    is_marked: bool,
}

pub(super) fn text_part(letters: &[u16], start: usize, end: usize) -> String {
    let end = end.min(letters.len());
    String::from_utf16_lossy(&letters[start.min(end)..end])
}

/// The whole message, cut around its `highlights`.
pub(super) fn passages(letters: &[u16], mut highlights: Vec<(usize, usize)>) -> Vec<Passage> {
    highlights.sort_by_key(|(start, _)| *start);
    let mut passages = Vec::new();
    let mut add = |start: usize, end: usize, is_marked: bool| {
        if start < end {
            passages.push(Passage {
                text: text_part(letters, start, end),
                is_marked,
            });
        }
    };
    let mut at = 0;
    for (start, end) in highlights {
        if start < at {
            continue;
        }
        add(at, start, false);
        add(start, end, true);
        at = end;
    }
    add(at, letters.len(), false);
    passages
}
