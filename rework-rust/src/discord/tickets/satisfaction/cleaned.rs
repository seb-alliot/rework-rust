//! What a member writes, made harmless before it is kept: whatever shows it later, on
//! Discord or not, has nothing left to do.
// Bot: ticketSatisfactionService.ts, `sanitizeSatisfactionComment`.
use base_writing::sent_values::cut_text;

/// Put after an `@`, it names nobody and doesn't show.
const BREAK: char = '\u{200b}';

/// `written` without hidden characters nor mentions, cut to `longest`.
pub(super) fn cleaned(written: &str, longest: usize) -> String {
    let lines = written.replace("\r\n", "\n").replace('\r', "\n");
    let shown: String = lines.chars().filter(|c| !is_hidden(*c)).collect();
    let harmless = without_mentions(&shown);
    let spaced = shortened(&harmless, |c| c == '\n', "\n\n");
    let spaced = shortened(&spaced, |c| matches!(c, ' ' | '\t'), "  ");
    cut_text(spaced.trim(), longest).to_string()
}

/// Control characters, and those that hide a text or turn it around. Line breaks and tabs
/// stay.
fn is_hidden(character: char) -> bool {
    matches!(character,
        '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{7f}'
        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}' | '\u{206a}'..='\u{206f}' | '\u{feff}')
}

/// `@everyone`, `@here`, and the members and roles named, all left readable.
fn without_mentions(text: &str) -> String {
    let mut harmless = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['@', '<']) {
        harmless.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some((id, after)) = named(rest) {
            harmless.extend(['@', BREAK]);
            harmless.push_str(id);
            rest = after;
            continue;
        }
        if calls_everyone(rest) {
            harmless.extend(['@', BREAK]);
        } else {
            harmless.push_str(&rest[..1]);
        }
        rest = &rest[1..];
    }
    harmless.push_str(rest);
    harmless
}

/// The identifier in the `<@id>`, `<@!id>` or `<@&id>` that `text` starts with, and what
/// follows.
fn named(text: &str) -> Option<(&str, &str)> {
    let inside = text.strip_prefix("<@")?;
    let inside = inside.strip_prefix(['!', '&']).unwrap_or(inside);
    let (id, after) = inside.split_once('>')?;
    let is_id = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    is_id.then_some((id, after))
}

fn calls_everyone(text: &str) -> bool {
    ["@everyone", "@here"].iter().any(|call| {
        let start = text.get(..call.len());
        let next = text.as_bytes().get(call.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(call))
            && !next.is_some_and(|next| next.is_ascii_alphanumeric() || *next == b'_')
    })
}

/// Each run of three or more characters that are `of_kind`, written `short` instead.
fn shortened(text: &str, of_kind: fn(char) -> bool, short: &str) -> String {
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(of_kind) {
        let (before, from) = rest.split_at(start);
        let (run, after) = from.split_at(from.find(|c| !of_kind(c)).unwrap_or(from.len()));
        written.push_str(before);
        // One byte each: line breaks, spaces and tabs.
        written.push_str(if run.len() >= 3 { short } else { run });
        rest = after;
    }
    written.push_str(rest);
    written
}
