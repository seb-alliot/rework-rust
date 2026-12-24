//! How a sanction is named, as `lib/sanctions/formatters.ts`.
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// `weight` tells a reminder (a warn of weight 0) from a warning.
pub fn type_label(kind: &str, weight: Option<i64>) -> String {
    match kind {
        "WARN" if weight == Some(0) => text("fmt_type_reminder"),
        "WARN" => text("fmt_type_warn"),
        "KICK" => text("fmt_type_kick"),
        "TIMEOUT" => text("fmt_type_timeout"),
        "TEMP_BAN" => text("fmt_type_temp_ban"),
        "BAN" => text("fmt_type_ban"),
        "JAIL" => text("fmt_type_jail"),
        other => other.to_string(),
    }
}

pub fn status_label(status: &str) -> String {
    match status {
        "ACTIVE" => "Active".to_string(),
        "RESOLVED" => text("fmt_status_resolved"),
        _ => text("fmt_status_failed"),
    }
}

/// `1j 2h 5m`. The days were written `j` in every language: they are those of
/// the page's.
pub fn duration_label(seconds: Option<i64>) -> String {
    let Some(seconds) = seconds.filter(|seconds| *seconds != 0) else {
        return "N/A".to_string();
    };
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    let mut parts = Vec::new();
    if days != 0 {
        parts.push(text_with("home_short_days", &[("n", &days.to_string())]));
    }
    if hours != 0 {
        parts.push(format!("{hours}h"));
    }
    if minutes != 0 {
        parts.push(format!("{minutes}m"));
    }
    if parts.is_empty() {
        format!("{seconds}s")
    } else {
        parts.join(" ")
    }
}
