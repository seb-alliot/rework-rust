//! The settings of AegisAI, and the modules drawn from it.
mod action_cards;
mod defaults_and_presets;
mod modules;

use runique::prelude::*;

use super::Scale;
use action_cards::{action, exempt, models, scope};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use defaults_and_presets::{PRESETS, Preset};
use page_settings_cards::{self as settings_cards, Card, Config};
use tools::{forms::form_choices::Choice, writing::translated_texts::text};

pub use defaults_and_presets::{defaults, offer};
pub use modules::load_modules;

#[derive(Serialize)]
pub struct Settings {
    /// As `components/actions/segmented.html` takes them.
    presets: Vec<Preset>,
    preset: &'static str,
    review: i64,
    auto: i64,
    scale: Scale,
    action: Card,
    models: Card,
    scope: Card,
    exempt: Card,
}

impl Settings {
    /// `config`, with the places its fields offer.
    pub async fn load(visit: &Visit, config: &Config) -> Self {
        let (channels, places, roles) = tokio::join!(
            server_choices::text_channels(visit),
            server_choices::categories_and_channels(visit),
            server_choices::roles(visit),
        );
        Self::of(
            config,
            &channels.unwrap_or_default(),
            &places.unwrap_or_default(),
            &roles.unwrap_or_default(),
        )
    }

    fn of(config: &Config, channels: &[Choice], places: &[Choice], roles: &[Choice]) -> Self {
        let review = settings_cards::whole_number_in(config, "reviewThreshold").unwrap_or(80);
        let auto = settings_cards::whole_number_in(config, "autoThreshold").unwrap_or(95);
        let preset = PRESETS
            .iter()
            .find(|(_, r, a)| *r == review && *a == auto)
            .map_or("custom", |(id, ..)| *id);
        let mut presets: Vec<Preset> = PRESETS
            .iter()
            .map(|&(value, review, auto)| Preset {
                value,
                label: text(&format!("aegis_preset_{value}")),
                icon: "",
                title: "",
                review,
                auto,
            })
            .collect();
        presets.push(Preset {
            value: "custom",
            label: text("aegis_preset_custom"),
            icon: "",
            title: "",
            review: -1,
            auto: -1,
        });
        let mut cards = [
            action(config, channels),
            models(config),
            scope(config),
            exempt(config, places, roles),
        ];
        settings_cards::settle_visible_parts(&mut cards, config);
        let [action, models, scope, exempt] = cards;
        Self {
            presets,
            preset,
            review,
            auto,
            scale: Scale::of(review, auto),
            action,
            models,
            scope,
            exempt,
        }
    }
}
