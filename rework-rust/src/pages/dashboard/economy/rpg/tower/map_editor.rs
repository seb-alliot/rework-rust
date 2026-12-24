//! The floors drawn by the server. The editor is drawn by its script, from the
//! data written here in the page; the bot checks everything again.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Tower, texts::EDITOR_TEXTS};
use crate::pages::dashboard::{
    economy::rpg::Known,
    shared::{
        form_choices::SelectOption,
        translated_texts::{text, text_with, texts, without_custom_emoji},
    },
};

/// A family of rooms: its name, its icon, and its rooms with their icon.
type RoomFamily = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// The rooms by family, each with its icon. A prisoner is a fight and someone
/// met: it is in both.
const FAMILIES: [RoomFamily; 5] = [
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

const MODIFIERS: [&str; 7] = [
    "NONE", "FLOODED", "BURNING", "BLESSED", "MIST", "FROST", "MOONLESS",
];
const THEMES: [&str; 8] = [
    "AUTO", "STONE", "MOSS", "CRYPT", "ICE", "FORGE", "ARCANE", "ABYSS",
];
const TRAITS: [&str; 6] = [
    "ARMORED",
    "VAMPIRIC",
    "SWIFT",
    "THORNY",
    "BERSERK",
    "REGENERATING",
];
const MOST_TRAITS: i64 = 2;
const MECHANICS: [&str; 5] = ["RANDOM", "NONE", "SHIELD", "SUMMONER", "PHASES"];
const EVENTS: [&str; 6] = [
    "RANDOM",
    "BLOOD_ALTAR",
    "GAMBLER",
    "SPRING",
    "BLACKSMITH",
    "CURSED_PACT",
];
const CAPTIVES: [&str; 4] = ["RANDOM", "GOLD", "POTION", "ALLY"];
const CHESTS: [&str; 3] = ["BOTH", "GOLD", "GEAR"];
const OFFERS: [&str; 3] = ["POTION", "HEAL", "GEAR"];
/// Out of 100.
const POWERS: [i64; 8] = [50, 75, 100, 125, 150, 200, 250, 300];
const WAVES: [i64; 4] = [2, 3, 4, 5];
const RADII: [i64; 6] = [1, 2, 3, 4, 5, 6];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Foe {
    name: String,
    emoji: String,
    is_boss: bool,
    enabled: bool,
}

#[derive(Serialize)]
pub struct MapEditor {
    /// What the script starts from, safe between the tags of a `script`.
    data: String,
    writes: String,
    /// What to say once they are saved.
    saved: String,
    /// Draws a floor as the players will see it.
    previews: String,
    smallest: i64,
    largest: i64,
    most_floors: String,
    families: Vec<Family>,
    modifiers: Vec<SelectOption>,
    themes: Vec<SelectOption>,
    powers: Vec<Pick>,
    waves: Vec<Pick>,
    radii: Vec<Pick>,
    traits_label: String,
    traits: Vec<Pick>,
    mechanics: Vec<Pick>,
    events: Vec<Pick>,
    captives: Vec<Pick>,
    chests: Vec<Pick>,
    offers: Vec<Pick>,
    after_note: String,
}

#[derive(Serialize)]
struct Family {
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
struct Pick {
    value: String,
    label: String,
    hint: String,
}

impl MapEditor {
    pub fn of(
        floors: Vec<Value>,
        after: &str,
        is_clan: bool,
        tower: &Tower,
        known: &Known,
    ) -> Self {
        let limits = &tower.limits;
        let path = if is_clan { "tower/clan" } else { "tower" };
        let data = json!({
            "floors": floors,
            "foes": tower.foes.iter().map(Foe::choice).collect::<Vec<_>>(),
            // The deaths are only counted in the climbs done alone.
            "deaths": if is_clan { json!({}) } else { tower.death_map.clone() },
            "growth": tower.settings.floor_growth_percent,
            "loops": after == "LOOP",
            "mayEdit": known.may_manage,
            "size": limits.map_size,
            "mostRooms": limits.map_rooms_max,
            "mostFloors": limits.floors_max,
            "texts": texts(EDITOR_TEXTS),
        });
        Self {
            data: data.to_string().replace('<', "\\u003c"),
            writes: format!("POST {}/{path}/layout", known.api),
            saved: text(if is_clan {
                "api_ok_save_rpg_clan_tower_layout"
            } else {
                "api_ok_save_rpg_tower_layout"
            }),
            previews: format!("POST {}/tower/preview", known.api),
            smallest: limits.map_size.min,
            largest: limits.map_size.max,
            most_floors: text_with(
                "eco_tower_floors_max",
                &[("max", &limits.floors_max.to_string())],
            ),
            families: FAMILIES.into_iter().map(Family::of).collect(),
            modifiers: named(&MODIFIERS, "eco_tower_modifier"),
            themes: named(&THEMES, "eco_tower_theme"),
            powers: POWERS
                .into_iter()
                .map(|power| Pick {
                    value: power.to_string(),
                    label: format!("×{}", power as f64 / 100.0),
                    hint: String::new(),
                })
                .collect(),
            waves: numbers(&WAVES),
            radii: numbers(&RADII),
            traits_label: text_with("eco_tower_map_traits", &[("max", &MOST_TRAITS.to_string())]),
            traits: options(&TRAITS, "eco_tower_trait", true),
            mechanics: options(&MECHANICS, "eco_tower_mechanic", true),
            events: options(&EVENTS, "eco_tower_event", true),
            captives: options(&CAPTIVES, "eco_tower_captive", false),
            chests: options(&CHESTS, "eco_tower_map_chest", false),
            offers: options(&OFFERS, "eco_tower_offer", false),
            after_note: text(if after == "LOOP" {
                "eco_tower_floors_after_loop_note"
            } else {
                "eco_tower_floors_after_generate_note"
            }),
        }
    }
}

impl Foe {
    /// As the script takes it.
    fn choice(&self) -> Value {
        let mut label = format!("{} {}", without_custom_emoji(&self.emoji), self.name);
        if !self.enabled {
            label = format!("{label} · {}", text("eco_tower_map_foe_disabled"));
        }
        json!({ "name": self.name, "label": label.trim(), "isBoss": self.is_boss })
    }
}

impl Family {
    fn of((id, icon, rooms): RoomFamily) -> Self {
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

fn named(ids: &[&str], prefix: &str) -> Vec<SelectOption> {
    ids.iter()
        .map(|id| SelectOption::of(id, &format!("{prefix}_{}", id.to_lowercase()), false))
        .collect()
}

fn numbers(values: &[i64]) -> Vec<Pick> {
    values
        .iter()
        .map(|value| Pick {
            value: value.to_string(),
            label: value.to_string(),
            hint: String::new(),
        })
        .collect()
}

fn options(ids: &[&str], prefix: &str, has_hints: bool) -> Vec<Pick> {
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
