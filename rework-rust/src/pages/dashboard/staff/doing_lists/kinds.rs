//! The names the page gives to what the bot holds as codes: the types of card,
//! the priorities, the links and the modules a card comes from.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::text;

/// As a `select` of the card's file takes it.
#[derive(Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

impl Choice {
    pub fn of(value: &str, label: String) -> Self {
        Self {
            value: value.to_string(),
            label,
        }
    }
}

/// The type of a card, with the icon that tells it.
#[derive(Serialize)]
pub struct Kind {
    /// `task`, `bug`, `story` or `epic`: the stylesheet colors it by that.
    pub name: &'static str,
    pub label: String,
    pub icon: &'static str,
}

const TASK: &str = "TASK";
pub const KINDS: [&str; 4] = [TASK, "BUG", "STORY", "EPIC"];

impl Kind {
    /// A type the page doesn't know is shown as a task.
    pub fn of(kind: &str) -> Self {
        let (name, label, icon) = match kind {
            "BUG" => ("bug", "dl_type_bug", "bug"),
            "STORY" => ("story", "dl_type_story", "bookmark"),
            "EPIC" => ("epic", "dl_type_epic", "zap"),
            _ => ("task", "dl_type_task", "check-square"),
        };
        Self {
            name,
            label: text(label),
            icon,
        }
    }
}

pub const PRIORITIES: [&str; 3] = ["LOW", "MEDIUM", "HIGH"];

/// The name of a priority and the tone of its badge.
pub fn priority(priority: &str) -> Option<(String, &'static str)> {
    let (label, tone) = match priority {
        "LOW" => ("dl_priority_low", "neutral"),
        "MEDIUM" => ("dl_priority_medium", "warning"),
        "HIGH" => ("dl_priority_high", "danger"),
        _ => return None,
    };
    Some((text(label), tone))
}

const BLOCKS: &str = "BLOCKS";
const DUPLICATES: &str = "DUPLICATES";

/// The links a card can be given, seen from it: `BLOCKS:in` when the other card
/// blocks it.
pub fn link_kinds() -> Vec<Choice> {
    [
        ("BLOCKS:out", BLOCKS, false),
        ("BLOCKS:in", BLOCKS, true),
        ("RELATES:out", "RELATES", false),
        ("DUPLICATES:out", DUPLICATES, false),
        ("DUPLICATES:in", DUPLICATES, true),
    ]
    .iter()
    .map(|&(value, kind, inward)| Choice::of(value, link_label(kind, inward)))
    .collect()
}

/// `bloque`, or `est bloquée par` seen from the card the link points to.
pub fn link_label(kind: &str, inward: bool) -> String {
    text(match (kind, inward) {
        (BLOCKS, false) => "dl_link_blocks",
        (BLOCKS, true) => "dl_link_blocked_by",
        (DUPLICATES, false) => "dl_link_duplicates",
        (DUPLICATES, true) => "dl_link_duplicated_by",
        _ => "dl_link_relates",
    })
}

pub fn is_block(kind: &str) -> bool {
    kind == BLOCKS
}

/// The planning: its tasks come into every list.
pub const TASKS: &str = "tasks";
/// The modules a list can take elements from.
pub const MODULES: [&str; 2] = ["suggestions", "tickets"];

/// The name of the module a card comes from.
pub fn source_name(source: &str) -> String {
    match source {
        TASKS => text("dl_source_tasks"),
        "suggestions" => text("mod_suggestions_name"),
        "tickets" => text("mod_tickets_name"),
        other => other.to_string(),
    }
}

/// A label with the hue of its dot, drawn from its letters as the Svelte page
/// does.
#[derive(Serialize)]
pub struct Label {
    pub name: String,
    pub hue: u32,
}

impl Label {
    pub fn of(name: &str) -> Self {
        let hue = name.chars().fold(0, |hash, letter| {
            // The first UTF-16 unit of the letter, as `charCodeAt(0)` gives it.
            let unit = letter.encode_utf16(&mut [0; 2])[0];
            (hash * 31 + u32::from(unit)) % 360
        });
        Self {
            name: name.to_string(),
            hue,
        }
    }
}
