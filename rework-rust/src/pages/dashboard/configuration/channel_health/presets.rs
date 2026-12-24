//! The settings ready to use.
use runique::prelude::*;

use super::{bot_answers::Settings, channels::Tiles};
use formulaires::channels_management::{AppliedPreset, BALANCED, PRESETS};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// How the presets are shown, in their order: icon, name and description.
const SHOWN_PRESETS: [(&str, &str, &str); 3] = [
    ("moon", "ch_preset_lenient_name", "ch_preset_lenient_desc"),
    ("star", "ch_preset_balanced_name", "ch_preset_balanced_desc"),
    (
        "alert-triangle",
        "ch_preset_strict_name",
        "ch_preset_strict_desc",
    ),
];

#[derive(Serialize)]
pub(super) struct Presets {
    pub(super) form: AppliedPreset,
    /// Where it is sent.
    pub(super) action: String,
    is_on: bool,
    cards: Vec<Card>,
}

#[derive(Serialize)]
struct Card {
    icon: &'static str,
    name: String,
    description: String,
    is_current: bool,
    is_advised: bool,
    tiles: Option<Tiles>,
    /// What applies it; `None` for the server's own limits.
    preset: Option<&'static str>,
    detail: String,
}

impl Presets {
    pub(super) fn of(
        form: AppliedPreset,
        saved: Option<&Settings>,
        action: String,
        config: &str,
    ) -> Self {
        let current = saved.map(|saved| saved.limits);
        let is_own = current.filter(|current| PRESETS.iter().all(|(_, limits)| limits != current));
        let mut cards: Vec<_> = PRESETS
            .into_iter()
            .zip(SHOWN_PRESETS)
            .map(|((preset, limits), (icon, name, description))| Card {
                icon,
                name: text(name),
                description: text(description),
                is_current: current == Some(limits),
                is_advised: preset == BALANCED,
                tiles: Some(Tiles::of(limits)),
                preset: Some(preset),
                detail: String::new(),
            })
            .collect();
        cards.push(Card {
            icon: "settings",
            name: text("ch_preset_custom_name"),
            description: text("ch_preset_custom_desc"),
            is_current: is_own.is_some(),
            is_advised: false,
            tiles: is_own.map(Tiles::of),
            preset: None,
            detail: config.to_string(),
        });
        Self {
            form,
            action,
            is_on: saved.is_none_or(|saved| saved.enabled),
            cards,
        }
    }
}
