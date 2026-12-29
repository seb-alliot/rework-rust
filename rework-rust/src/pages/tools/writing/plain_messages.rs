//! The notifications are written for Discord: a page shows them without its marks, as
//! `plainNotification.ts` of the former dashboard.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::translated_texts::date_and_time;

/// `text` without its bold, its links, its quotes, and its dates written where `zone` is.
pub fn plain_message(text: &str, zone: &Tz) -> String {
    with_dates(&without_links(&without_bold(&without_quotes(text))), zone)
}

fn without_quotes(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for (at, line) in text.split('\n').enumerate() {
        if at > 0 {
            plain.push('\n');
        }
        let quoted = line.strip_prefix('>');
        plain.push_str(quoted.map_or(line, |quoted| quoted.strip_prefix(' ').unwrap_or(quoted)));
    }
    plain
}

fn without_bold(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("**")
        && let Some((bold, next)) = after.split_once("**")
    {
        plain.push_str(before);
        plain.push_str(bold);
        rest = next;
    }
    plain + rest
}

/// `[label](address)` becomes `label`.
fn without_links(text: &str) -> String {
    replaced(text, '[', |tag| {
        let (label, after) = tag.split_once(']')?;
        let (address, rest) = after.strip_prefix('(')?.split_once(')')?;
        let is_link =
            !label.is_empty() && !address.is_empty() && !address.contains(char::is_whitespace);
        is_link.then(|| (label.to_string(), rest))
    })
}

/// `<t:1766300000:R>` becomes its date.
fn with_dates(text: &str, zone: &Tz) -> String {
    replaced(text, '<', |tag| {
        let (inside, rest) = tag.strip_prefix("t:")?.split_once('>')?;
        let seconds = inside.split(':').next()?.parse().ok()?;
        let date = DateTime::from_timestamp(seconds, 0)?;
        Some((date_and_time(&date, zone), rest))
    })
}

/// `text`, where what follows each `mark` is read by `read`: what takes its place, and
/// what comes next; `None` leaves it as it is.
fn replaced<'a>(
    text: &'a str,
    mark: char,
    read: impl Fn(&'a str) -> Option<(String, &'a str)>,
) -> String {
    let mut written = String::new();
    let mut rest = text;
    while let Some((before, tag)) = rest.split_once(mark) {
        written.push_str(before);
        rest = match read(tag) {
            Some((instead, next)) => {
                written.push_str(&instead);
                next
            }
            None => {
                written.push(mark);
                tag
            }
        };
    }
    written + rest
}
