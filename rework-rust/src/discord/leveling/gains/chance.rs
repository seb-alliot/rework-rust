//! What is left to chance in a gain.
use base_security::crypto::random_bytes;

/// A whole number from `lowest` to `highest`, both included.
pub fn between(lowest: i64, highest: i64) -> i64 {
    let choices = highest.saturating_sub(lowest).saturating_add(1);
    let choices = u64::try_from(choices).unwrap_or(0).max(1);
    let drawn = random_bytes::<8>().map_or(0, u64::from_le_bytes) % choices;
    lowest.saturating_add_unsigned(drawn)
}
