//! What a member may send, without Discord nor the database
//! (`confessionPolicy.ts`), and the words the server refuses.
pub(super) mod filter_words;
mod keywords;
pub(super) mod masks;

use runique::chrono::{NaiveDateTime, TimeDelta};

use base_writing::sent_values::length;

/// As a browser counts it.
pub const LONGEST_TEXT: usize = 1500;

/// Why nothing was published.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NotSent {
    Empty,
    TooLong,
    Mention,
    /// The seconds left to wait.
    TooSoon(i64),
    /// A word the server refuses.
    Blocked,
    NotConfigured,
    /// The staff has no private log to review it in.
    NoReview,
    Failed,
    /// The confession takes no reply.
    Closed,
}

/// The text to keep, or why it can't be sent. `last` is when the member last sent one.
pub(super) fn accepted(
    text: &str,
    last: Option<NaiveDateTime>,
    cooldown_seconds: i32,
    now: NaiveDateTime,
) -> Result<&str, NotSent> {
    let text = text.trim();
    if text.is_empty() {
        return Err(NotSent::Empty);
    }
    if length(text) > LONGEST_TEXT {
        return Err(NotSent::TooLong);
    }
    if holds_mention(text) {
        return Err(NotSent::Mention);
    }
    if let Some(last) = last {
        let free_at = last + TimeDelta::seconds(cooldown_seconds.into());
        let left = (free_at - now).num_milliseconds();
        if left > 0 {
            return Err(NotSent::TooSoon((left + 999) / 1000));
        }
    }
    Ok(text)
}

/// `@everyone`, `@here`, a member or a role.
fn holds_mention(text: &str) -> bool {
    text.match_indices('@').any(|(at, _)| {
        let after = &text[at + 1..];
        calls_everyone(after) || (text[..at].ends_with('<') && names_someone(after))
    })
}

fn calls_everyone(after: &str) -> bool {
    ["everyone", "here"].into_iter().any(|name| {
        let is_named = after
            .get(..name.len())
            .is_some_and(|word| word.eq_ignore_ascii_case(name));
        let goes_on = |next: char| next.is_ascii_alphanumeric() || next == '_';
        is_named && !after[name.len()..].starts_with(goes_on)
    })
}

/// After `<@`: `123>`, `!123>` or `&123>`.
fn names_someone(after: &str) -> bool {
    let id = after.strip_prefix(['!', '&']).unwrap_or(after);
    let rest = id.trim_start_matches(|next: char| next.is_ascii_digit());
    rest.len() < id.len() && rest.starts_with('>')
}
