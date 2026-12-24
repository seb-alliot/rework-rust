//! The rooms a floor can hold.
use runique::prelude::*;

use pages_core::dashboard::shared::{
    forms::form_choices::SelectOption, writing::translated_texts::text,
};

/// A family of rooms: its name, its icon, and its rooms with their icon.
pub(super) type RoomFamily = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// The rooms by family, each with its icon. A prisoner is a fight and someone
/// met: it is in both.
pub(super) const FAMILIES: [RoomFamily; 5] = [
    (
        "ENTRY",
        "log-in",
        &[
            ("START", "door-open"),
            ("WELL", "circle-dot"),
            ("ENTRANCE", "log-in"),
        ],
    ),
    (
        "MONSTERS",
        "swords",
        &[
            ("MONSTER", "swords"),
            ("ELITE", "skull"),
            ("TRIAL", "hourglass"),
            ("MIMIC", "ghost"),
            ("AMBUSH", "eye"),
            ("WANDERER", "route"),
            ("PRISONER", "lock"),
        ],
    ),
    (
        "EXITS",
        "flag",
        &[
            ("BOSS", "crown"),
            ("STAIRS", "arrow-up-circle"),
            ("GATE", "flag"),
            ("SEAL", "target"),
            ("EXIT", "arrow-up"),
            ("COLLAPSE", "trending-down"),
            ("TOLL", "coins"),
        ],
    ),
    (
        "NPC",
        "users",
        &[
            ("MERCHANT", "shopping-cart"),
            ("MERCENARY", "user-plus"),
            ("MENTOR", "book-open"),
            ("ORACLE", "compass"),
            ("PRISONER", "lock"),
        ],
    ),
    (
        "OTHER",
        "layout-grid",
        &[
            ("CHEST", "package-open"),
            ("CAMPFIRE", "flame"),
            ("FOUNTAIN", "heart-handshake"),
            ("SHRINE", "sparkles"),
            ("EVENT", "help-circle"),
            ("TRAP", "alert-triangle"),
            ("WARP_A", "zap"),
            ("WARP_B", "zap"),
            ("EMPTY", "square"),
        ],
    ),
];

/// The family open first.
const USUAL_FAMILY: &str = "MONSTERS";

pub(super) const MODIFIERS: [&str; 7] = [
    "NONE", "FLOODED", "BURNING", "BLESSED", "MIST", "FROST", "MOONLESS",
];

pub(super) const THEMES: [&str; 8] = [
    "AUTO", "STONE", "MOSS", "CRYPT", "ICE", "FORGE", "ARCANE", "ABYSS",
];

pub(super) const TRAITS: [&str; 6] = [
    "ARMORED",
    "VAMPIRIC",
    "SWIFT",
    "THORNY",
    "BERSERK",
    "REGENERATING",
];

pub(super) const MOST_TRAITS: i64 = 2;

pub(super) const MECHANICS: [&str; 5] = ["RANDOM", "NONE", "SHIELD", "SUMMONER", "PHASES"];

pub(super) const EVENTS: [&str; 6] = [
    "RANDOM",
    "BLOOD_ALTAR",
    "GAMBLER",
    "SPRING",
    "BLACKSMITH",
    "CURSED_PACT",
];

pub(super) const CAPTIVES: [&str; 4] = ["RANDOM", "GOLD", "POTION", "ALLY"];

pub(super) const CHESTS: [&str; 3] = ["BOTH", "GOLD", "GEAR"];

pub(super) const OFFERS: [&str; 3] = ["POTION", "HEAL", "GEAR"];

/// Out of 100.
pub(super) const POWERS: [i64; 8] = [50, 75, 100, 125, 150, 200, 250, 300];

pub(super) const WAVES: [i64; 4] = [2, 3, 4, 5];

pub(super) const RADII: [i64; 6] = [1, 2, 3, 4, 5, 6];

#[derive(Serialize)]
pub(super) struct Family {
    id: &'static str,
    icon: &'static str,
    label: String,
    hint: String,
    is_open: bool,
    /// Only the exits have one.
    rule: Option<String>,
    rooms: Vec<Room>,
}

#[derive(Serialize)]
struct Room {
    id: &'static str,
    icon: &'static str,
    label: String,
    hint: String,
}

/// A value of a setting of a room.
#[derive(Serialize)]
pub(super) struct Pick {
    pub(super) value: String,
    pub(super) label: String,
    pub(super) hint: String,
}

impl Family {
    pub(super) fn of((id, icon, rooms): RoomFamily) -> Self {
        let name = format!("eco_tower_category_{}", id.to_lowercase());
        Self {
            id,
            icon,
            label: text(&name),
            hint: text(&format!("{name}_tip")),
            is_open: id == USUAL_FAMILY,
            rule: (id == "EXITS").then(|| text("eco_tower_category_exits_rule")),
            rooms: rooms
                .iter()
                .map(|&(id, icon)| {
                    let name = format!("eco_tower_room_{}", id.to_lowercase());
                    // Both ends of a portal are told the same way.
                    let hint = if id.starts_with("WARP") {
                        "eco_tower_room_warp"
                    } else {
                        name.as_str()
                    };
                    Room {
                        id,
                        icon,
                        label: text(&name),
                        hint: text(&format!("{hint}_tip")),
                    }
                })
                .collect(),
        }
    }
}

pub(super) fn named(ids: &[&str], prefix: &str) -> Vec<SelectOption> {
    ids.iter()
        .map(|id| SelectOption::of(id, &format!("{prefix}_{}", id.to_lowercase()), false))
        .collect()
}

pub(super) fn numbers(values: &[i64]) -> Vec<Pick> {
    values
        .iter()
        .map(|value| Pick {
            value: value.to_string(),
            label: value.to_string(),
            hint: String::new(),
        })
        .collect()
}

pub(super) fn options(ids: &[&str], prefix: &str, has_hints: bool) -> Vec<Pick> {
    ids.iter()
        .map(|id| {
            let name = format!("{prefix}_{}", id.to_lowercase());
            let label = match *id {
                // What any of them can be.
                "RANDOM" if has_hints => text("eco_tower_choice_random"),
                "NONE" => text("eco_tower_choice_none"),
                _ => text(&name),
            };
            Pick {
                value: (*id).to_owned(),
                label,
                hint: if has_hints {
                    text(&format!("{name}_tip"))
                } else {
                    String::new()
                },
            }
        })
        .collect()
}
