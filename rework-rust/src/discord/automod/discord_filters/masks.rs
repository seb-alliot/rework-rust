//! Hiding some passages of a message, and leaving the rest of it readable.
// Bot: censorship.ts, `mergeRanges`, `censorContent`.
use runique::translation::Lang;

use base_security::crypto::random_bytes;
use base_writing::sent_values::{cut_text, length};
use guild_moderation::bot_texts::said;

/// What Discord takes in a message.
const LONGEST_MESSAGE: usize = 2000;
/// No backquote: they are shown between two.
const SIGNS: [char; 13] = [
    'ß', '@', '?', '€', '£', '&', '%', '#', '!', 'æ', '$', '§', '¤',
];
const FEWEST_SIGNS: usize = 4;
const MOST_SIGNS: usize = 16;

/// Of two passages that meet, the last of these names what is hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Word,
    Link,
    Invitation,
}

/// A passage to hide, in bytes.
#[derive(Clone, Copy)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

/// `content` with its passages hidden. After a link or an invitation, a word tells what the
/// gap was.
pub fn masked(content: &str, spans: &[Span], lang: Lang) -> String {
    let mut written = String::with_capacity(content.len());
    let mut at = 0;
    for span in merged(spans) {
        written.push_str(&content[at..span.start]);
        let signs = signs(length(&content[span.start..span.end]));
        written.push_str(&format!("`{signs}`"));
        let label = match span.kind {
            Kind::Word => None,
            Kind::Link => Some("x7_censorship_link_label"),
            Kind::Invitation => Some("x7_censorship_invite_label"),
        };
        if let Some(label) = label {
            written.push(' ');
            written.push_str(&said(lang, label, &[]));
        }
        at = span.end;
    }
    written.push_str(&content[at..]);
    if length(&written) > LONGEST_MESSAGE {
        written = format!("{}…", cut_text(&written, LONGEST_MESSAGE - 1));
    }
    written
}

/// In order, those that overlap or touch made one.
fn merged(spans: &[Span]) -> Vec<Span> {
    let mut sorted = spans.to_vec();
    sorted.sort_by_key(|span| span.start);
    let mut merged: Vec<Span> = Vec::with_capacity(sorted.len());
    for span in sorted {
        match merged.last_mut() {
            Some(last) if span.start <= last.end => {
                last.end = Ord::max(last.end, span.end);
                last.kind = Ord::max(last.kind, span.kind);
            }
            _ => merged.push(span),
        }
    }
    merged
}

/// About as many signs as what they hide.
fn signs(hidden: usize) -> String {
    let drawn = random_bytes::<MOST_SIGNS>().unwrap_or_default();
    let drawn = drawn.iter().take(hidden.clamp(FEWEST_SIGNS, MOST_SIGNS));
    drawn
        .map(|drawn| SIGNS[usize::from(*drawn) % SIGNS.len()])
        .collect()
}
