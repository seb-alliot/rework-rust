//! The steps of the setup, in order. `wizard.js` keeps those the member goes
//! through: a step whose track isn't picked is never shown.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::text;

pub struct Step {
    pub key: &'static str,
    /// The key of its text.
    pub label: &'static str,
    pub icon: &'static str,
    phase: &'static str,
    /// The track it belongs to; `None` for a step everyone goes through.
    track: Option<&'static str>,
    /// `existing` for a server already in place, `structured` for one that has
    /// something to match with the plan; `None` for any.
    requires: Option<&'static str>,
    /// `centered`, `split` with a preview at the side, or `stage`.
    pub layout: &'static str,
    /// The express setup keeps the usual answer instead of asking.
    is_in_express: bool,
    /// The part that holds it, one of `steps::SCREENS`: several steps may share one.
    screen: &'static str,
}

/// The step of a track, with a preview, on a part of its own name.
const fn of_track(
    key: &'static str,
    label: &'static str,
    icon: &'static str,
    phase: &'static str,
    track: &'static str,
) -> Step {
    Step {
        key,
        label,
        icon,
        phase,
        track: Some(track),
        requires: None,
        layout: "split",
        is_in_express: true,
        screen: key,
    }
}

/// A step out of the tracks, centred.
const fn for_everyone(
    key: &'static str,
    label: &'static str,
    icon: &'static str,
    phase: &'static str,
    screen: &'static str,
) -> Step {
    Step {
        key,
        label,
        icon,
        phase,
        track: None,
        requires: None,
        layout: "centered",
        is_in_express: true,
        screen,
    }
}

pub static STEPS: [Step; 20] = [
    // A server already in place: its state, then what is taken over, before the
    // tracks. A new one only sees `tracks`, which then asks both questions.
    Step {
        requires: Some("existing"),
        ..for_everyone("kind", "onb_step_start", "search", "discovery", "tracks")
    },
    Step {
        requires: Some("existing"),
        ..for_everyone(
            "migration-bots",
            "onb_step_migration_bots",
            "radar",
            "discovery",
            "migration",
        )
    },
    Step {
        requires: Some("existing"),
        ..for_everyone(
            "migration-findings",
            "onb_step_migration_findings",
            "download",
            "discovery",
            "migration",
        )
    },
    for_everyone(
        "tracks",
        "onb_step_tracks",
        "sparkles",
        "discovery",
        "tracks",
    ),
    Step {
        layout: "split",
        is_in_express: false,
        ..for_everyone("theme", "onb_step_theme", "compass", "setup", "theme")
    },
    of_track("tickets", "obs_support", "inbox", "build", "tickets"),
    // Before the structure: it decides what is left to create.
    Step {
        requires: Some("structured"),
        layout: "centered",
        ..of_track("map-access", "onb_step_map", "link", "build", "structure")
    },
    of_track(
        "structure",
        "obs_structure",
        "layout-grid",
        "build",
        "structure",
    ),
    Step {
        is_in_express: false,
        ..of_track(
            "moderation",
            "obs_moderation",
            "shield",
            "build",
            "moderation",
        )
    },
    of_track("logs", "onb_step_logs", "scroll", "build", "logs"),
    of_track("staff", "onb_step_staff", "users", "build", "staff"),
    Step {
        is_in_express: false,
        ..of_track("greeting", "obs_welcome", "door-open", "polish", "greeting")
    },
    of_track("rules", "obs_rules", "book-open", "polish", "rules"),
    of_track("levels", "obs_progress", "crown", "polish", "levels"),
    of_track("economy", "onb_step_economy", "coins", "polish", "economy"),
    of_track(
        "economy-shop",
        "onb_step_economy_shop",
        "shopping-bag",
        "polish",
        "economy",
    ),
    of_track(
        "animation",
        "onb_step_animation",
        "target",
        "polish",
        "animation",
    ),
    of_track(
        "animation-drops",
        "onb_step_animation_drops",
        "gift",
        "polish",
        "animation",
    ),
    of_track("mcp", "onb_step_mcp", "command", "launch", "mcp"),
    for_everyone("checkout", "obs_golive", "gem", "launch", "checkout"),
];

const PHASES: [(&str, &str); 5] = [
    ("discovery", "obs_discovery"),
    ("setup", "obs_server"),
    ("build", "obs_building"),
    ("polish", "obs_polish"),
    ("launch", "obs_launch"),
];

/// A step, for `wizard.js`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepLine {
    key: &'static str,
    label: String,
    phase: &'static str,
    track: Option<&'static str>,
    requires: Option<&'static str>,
    is_in_express: bool,
    screen: &'static str,
}

/// A part of the progress bar.
#[derive(Serialize)]
pub struct PhaseLine {
    key: &'static str,
    label: String,
}

pub fn lines() -> Vec<StepLine> {
    STEPS
        .iter()
        .map(|step| StepLine {
            key: step.key,
            label: text(step.label),
            phase: step.phase,
            track: step.track,
            requires: step.requires,
            is_in_express: step.is_in_express,
            screen: step.screen,
        })
        .collect()
}

pub fn phases() -> Vec<PhaseLine> {
    PHASES
        .into_iter()
        .map(|(key, label)| PhaseLine {
            key,
            label: text(label),
        })
        .collect()
}
