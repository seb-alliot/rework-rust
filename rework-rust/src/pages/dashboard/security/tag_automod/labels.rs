//! What the tags' automod says of its actions, triggers and states, as
//! `tagAutomodLabels.ts`.
use runique::{prelude::*, translation::current_lang};

use crate::pages::dashboard::shared::translated_texts::text;

/// The actions, the softest first, with their label, hint and icon.
pub const ACTIONS: [(&str, &str, &str); 10] = [
    ("ALERT", "tam_action_alert", "bell"),
    ("DM", "tam_action_dm", "message-circle"),
    ("TICKET", "tam_action_ticket", "ticket"),
    ("ROLE", "tam_action_role", "tag"),
    ("WARN", "tam_action_warn", "alert-triangle"),
    ("TIMEOUT", "tam_action_timeout", "clock"),
    ("JAIL", "tam_action_jail", "lock"),
    ("KICK", "tam_action_kick", "log-out"),
    ("SOFTBAN", "tam_action_softban", "user-x"),
    ("BAN", "tam_action_ban", "ban"),
];

/// Those that last a while, as `data-is` takes them.
pub const LASTING: &str = "TIMEOUT JAIL BAN";

/// Those an escalation may lead to.
pub const ESCALATIONS: [&str; 4] = ["TIMEOUT", "JAIL", "KICK", "BAN"];

pub fn lasts(action: &str) -> bool {
    LASTING.split(' ').any(|lasting| lasting == action)
}

pub fn action_label(action: &str) -> String {
    ACTIONS
        .iter()
        .find(|(value, ..)| *value == action)
        .map_or_else(|| action.to_string(), |(_, label, _)| text(label))
}

/// An action to pick, with what it does.
#[derive(Serialize)]
pub struct Action {
    pub value: &'static str,
    pub label: String,
    pub hint: String,
    pub icon: &'static str,
}

pub fn actions(among: impl Fn(&str) -> bool) -> Vec<Action> {
    ACTIONS
        .iter()
        .filter(|(value, ..)| among(value))
        .map(|(value, label, icon)| Action {
            value,
            label: text(label),
            hint: text(&format!("{label}_hint")),
            icon,
        })
        .collect()
}

pub fn trigger_label(trigger: &str) -> String {
    let name = match trigger {
        "JOIN" => "tam_trigger_join",
        "TAG_CHANGE" => "tam_trigger_tag_change",
        "RESCAN" => "tam_trigger_rescan",
        "WAVE" => "tam_trigger_wave",
        "NEW_ACCOUNT" => "tam_trigger_new_account",
        "MASS_ADOPT" => "tam_trigger_mass_adopt",
        "IMPERSONATION" => "tam_trigger_impersonation",
        "SHARED_LIST" => "tam_trigger_shared_list",
        "PRESET_LIST" => "tam_trigger_preset_list",
        "ALLOWLIST" => "tam_trigger_allowlist",
        "ESCALATION" => "tam_trigger_escalation",
        _ => return trigger.to_string(),
    };
    text(name)
}

/// The label of a state of the journal, and its tone.
pub fn status_of(status: &str) -> (String, &'static str) {
    let (name, tone) = match status {
        "APPLIED" => ("tam_status_applied", "success"),
        "DRY_RUN" => ("tam_status_dry_run", "neutral"),
        "PENDING" => ("tam_status_pending", "warning"),
        "RESOLVED" => ("tam_status_resolved", "primary"),
        "FAILED" => ("tam_status_failed", "error"),
        "SKIPPED" => ("tam_status_skipped", "neutral"),
        _ => return (status.to_string(), "neutral"),
    };
    (text(name), tone)
}

/// `1 j 6 h`, `30 min`: as `formatDuration` writes minutes, with the short units
/// of the browser.
pub fn minutes_written(minutes: i64) -> String {
    if minutes <= 0 {
        return String::new();
    }
    let (days, hours, rest) = (minutes / 1440, minutes % 1440 / 60, minutes % 60);
    let french = current_lang().code() == "fr";
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(if french {
            format!("{days} j")
        } else if days == 1 {
            "1 day".to_string()
        } else {
            format!("{days} days")
        });
    }
    if hours > 0 {
        parts.push(if french {
            format!("{hours} h")
        } else {
            format!("{hours} hr")
        });
    }
    if rest > 0 {
        parts.push(format!("{rest} min"));
    }
    parts.join(" ")
}

/// The label of `action`, followed by how long when it lasts.
pub fn action_text(action: &str, duration: Option<i64>) -> String {
    let label = action_label(action);
    match duration {
        Some(minutes) if minutes > 0 && lasts(action) => {
            format!("{label} · {}", minutes_written(minutes))
        }
        _ => label,
    }
}
