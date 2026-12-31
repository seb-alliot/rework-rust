//! The words of a scam that stay the same from one copy to the next
//! (`scamHeuristics.ts`, which writes what the database holds).
use super::addresses::{next_bare_domain, next_scheme, unmasked};
use base_writing::sent_values::cut_text;

/// A shorter text is too common to name a scam.
const SHORTEST: usize = 40;
const LONGEST: usize = 600;
const ADDRESS: &str = " <url> ";

/// What of a text stays the same from one copy to the next: neither the
/// amounts, the addresses, the mentions nor the case. `None` when too little
/// is left.
pub(super) fn what_stays(text: &str) -> Option<String> {
    let text = without_mentions(&unmasked(text).to_lowercase());
    let text = text.replace("@everyone", " ").replace("@here", " ");
    let text = without_addresses(&text);

    let mut out = String::new();
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter.is_ascii_digit() {
            // `3 500,50` is two numbers, `3.500,50` one.
            let mut ahead = letters.clone();
            while let Some(next) = ahead.next() {
                let is_between =
                    matches!(next, '.' | ',') && ahead.peek().is_some_and(char::is_ascii_digit);
                if !next.is_ascii_digit() && !is_between {
                    break;
                }
                letters.next();
            }
            out.push('#');
        } else if letter.is_alphanumeric() || matches!(letter, '#' | '<' | '>') {
            out.push(letter);
        } else {
            out.push(' ');
        }
    }
    let words: Vec<&str> = out.split_whitespace().collect();
    let words = words.join(" ");
    let kept = cut_text(&words, LONGEST);
    (kept.encode_utf16().count() >= SHORTEST).then(|| kept.to_string())
}

/// Without `<@123>`, `<#123>` nor `<:emoji:123>`.
fn without_mentions(text: &str) -> String {
    let is_number = |id: &str| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    let is_mention = |inside: &str| {
        let id = inside
            .strip_prefix("@!")
            .or_else(|| inside.strip_prefix("@&"))
            .or_else(|| inside.strip_prefix(['@', '#']));
        let emoji = inside.strip_prefix('a').unwrap_or(inside);
        let emoji = emoji
            .strip_prefix(':')
            .and_then(|emoji| emoji.split_once(':'));
        let is_name = |name: &str| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        };
        id.is_some_and(is_number) || emoji.is_some_and(|(name, id)| is_name(name) && is_number(id))
    };
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('<') {
        let (before, tag) = rest.split_at(at);
        out.push_str(before);
        match tag[1..].split_once('>') {
            Some((inside, after)) if is_mention(inside) => {
                out.push(' ');
                rest = after;
            }
            _ => {
                out.push('<');
                rest = &tag[1..];
            }
        }
    }
    out + rest
}

fn without_addresses(text: &str) -> String {
    let (mut whole, mut rest) = (String::new(), text);
    // Unlike a domain, an address replaced here may touch a word.
    while let Some((starts, after)) = next_scheme(rest, true) {
        whole.push_str(&rest[..starts]);
        whole.push_str(ADDRESS);
        let address = &rest[after..];
        rest = address
            .find(char::is_whitespace)
            .map_or("", |ends| &address[ends..]);
    }
    whole.push_str(rest);

    let (mut out, mut rest) = (String::new(), whole.as_str());
    while let Some((starts, ends)) = next_bare_domain(rest) {
        out.push_str(&rest[..starts]);
        out.push_str(ADDRESS);
        rest = &rest[ends..];
    }
    out + rest
}
