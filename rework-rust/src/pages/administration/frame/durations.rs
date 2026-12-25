//! How long something has lasted, in words.
use tools::writing::translated_texts::{number, text_with};

/// `3 j 4 h`, `4 h 12 min` or `12 min`.
pub fn uptime(seconds: i64) -> String {
    let (days, hours, minutes) = (
        seconds / 86_400,
        seconds % 86_400 / 3600,
        seconds % 3600 / 60,
    );
    let written = |name: &str, value: i64| text_with(name, &[("n", &number(value))]);
    if days > 0 {
        format!(
            "{} {}",
            written("age_days", days),
            written("age_hours", hours)
        )
    } else if hours > 0 {
        format!(
            "{} {}",
            written("age_hours", hours),
            written("age_minutes", minutes)
        )
    } else {
        written("age_minutes", minutes)
    }
}
