//! The floors drawn by the server. The editor is drawn by its script, from the
//! data written here in the page; the bot checks everything again.
mod rooms;

use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{Tower, texts::EDITOR_TEXTS};
use crate::Known;
use pages_core::dashboard::shared::{
    forms::form_choices::SelectOption,
    writing::translated_texts::{text, text_with, texts, without_custom_emoji},
};
use rooms::{
    CAPTIVES, CHESTS, EVENTS, FAMILIES, Family, MECHANICS, MODIFIERS, MOST_TRAITS, OFFERS, POWERS,
    Pick, RADII, THEMES, TRAITS, WAVES, named, numbers, options,
};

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
