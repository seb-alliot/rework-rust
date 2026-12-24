//! What the bot does to a member for their server tag, and for how long: in the
//! settings as in each rule.
use runique::prelude::*;

use form_shared::once_each;

/// From the mildest to the harshest.
pub const ACTIONS: [&str; 10] = [
    "ALERT", "DM", "TICKET", "ROLE", "WARN", "TIMEOUT", "JAIL", "KICK", "SOFTBAN", "BAN",
];
/// The action taken when none is picked.
pub const MILDEST_ACTION: &str = "ALERT";

/// Those that last a while.
const LASTING: [&str; 3] = ["TIMEOUT", "JAIL", "BAN"];

/// A year.
pub(super) const MOST_SANCTION_MINUTES: i32 = 365 * 24 * 60;
/// A server tag is four characters at most on Discord.
pub const LONGEST_TAG: usize = 4;

pub fn lasts(action: &str) -> bool {
    LASTING.contains(&action)
}

/// The actions a detection can take: neither a role nor a ticket.
pub fn is_for_detections(action: &str) -> bool {
    action != "ROLE" && action != "TICKET"
}

/// The tags of a text, separated by spaces, commas or semicolons, as Discord shows
/// them: in capitals.
pub fn tags_in(text: &str) -> Vec<String> {
    let entries = text.split(|letter: char| letter.is_whitespace() || ",;".contains(letter));
    once_each(entries.map(str::to_uppercase).filter(|tag| !tag.is_empty()))
}

/// The list `name`, which takes one of `values`.
pub(super) fn choice_field<'a>(
    name: &str,
    values: impl IntoIterator<Item = &'a str>,
) -> ChoiceField {
    values
        .into_iter()
        .fold(ChoiceField::new(name), |field, value| {
            field.add_choice(value, "")
        })
}

/// Minutes: the longest is brought back within its limit once sent.
pub(super) fn minutes(name: &str) -> NumericField {
    NumericField::integer(name)
        .min_i64(1, "")
        .max_i64(i64::from(i32::MAX), "")
}
