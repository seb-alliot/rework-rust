//! The texts of the setup steps, on the home page and on their own.
use crate::writing::translated_texts::text;

/// The steps with a text here; the others keep the server's.
const GUIDED_STEPS: [&str; 8] = [
    "logs",
    "moderator-role",
    "regulation",
    "security",
    "sanction-alerts",
    "tickets",
    "ticket-quotas",
    "welcome",
];

/// What the step `key` asks for, and why; `label` and `reason` when the
/// dashboard has no text of its own for it.
pub fn step_texts(key: &str, label: String, reason: Option<String>) -> (String, Option<String>) {
    let prefix = match key {
        "installed" | "timezone" => "setup_step",
        key if GUIDED_STEPS.contains(&key) => "home_step",
        _ => return (label, reason),
    };
    let name = key.replace('-', "_");
    (
        text(&format!("{prefix}_{name}_title")),
        Some(text(&format!("{prefix}_{name}_why"))),
    )
}

/// What to do once on the page of the step `key`, said beside its setting by
/// `components/dashboard/setting_guide.js`; `None` when there is nothing to show.
pub fn step_guide(key: &str) -> Option<String> {
    let name = key.replace('-', "_");
    GUIDED_STEPS
        .contains(&key)
        .then(|| text(&format!("home_step_{name}_guide")))
}
