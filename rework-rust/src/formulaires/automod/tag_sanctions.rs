//! What the bot does to a member for their server tag, and for how long: in the
//! settings as in each rule.

/// From the mildest to the harshest.
const ACTIONS: [&str; 10] = [
    "ALERT", "DM", "TICKET", "ROLE", "WARN", "TIMEOUT", "JAIL", "KICK", "SOFTBAN", "BAN",
];

/// A year.
pub(super) const MOST_SANCTION_MINUTES: i32 = 365 * 24 * 60;
/// A server tag is four characters at most on Discord.
pub(super) const LONGEST_TAG: usize = 4;

/// The action `sent` names, the mildest for one the bot doesn't know.
pub(super) fn action_in(sent: &str) -> &str {
    if ACTIONS.contains(&sent) {
        sent
    } else {
        ACTIONS[0]
    }
}
