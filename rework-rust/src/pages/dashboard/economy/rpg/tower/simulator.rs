//! Climbs played by the bot, to see how hard the tower is.
use runique::prelude::*;

use super::{overview::Tile, settings::Settings};
use crate::Known;
use pages_core::dashboard::shared::forms::shown_choices::Segment;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

const CLASSES: [(&str, &str); 3] = [
    ("WARRIOR", "eco_tower_sim_class_warrior"),
    ("RANGER", "eco_tower_sim_class_ranger"),
    ("MAGE", "eco_tower_sim_class_mage"),
];
const RUNS: [&str; 4] = ["25", "50", "100", "200"];
const USUAL_RUNS: &str = "50";

/// In the order of the bot's `TOWER_HEATS`: each one is a bit of what is sent.
const HEATS: [&str; 4] = [
    "eco_tower_sim_heat_ferocious",
    "eco_tower_sim_heat_famine",
    "eco_tower_sim_heat_greed",
    "eco_tower_sim_heat_dry",
];

#[derive(Serialize)]
pub struct Simulator {
    writes: String,
    classes: Vec<Segment>,
    class: &'static str,
    runs: Vec<Segment>,
    usual_runs: &'static str,
    heats: Vec<Heat>,
    /// Their values are written by the page's script, from the answer's field `id`.
    results: Vec<Outcome>,
}

#[derive(Serialize)]
struct Heat {
    bit: u32,
    name: String,
}

#[derive(Serialize)]
struct Outcome {
    id: &'static str,
    #[serde(flatten)]
    tile: Tile,
}

impl Simulator {
    pub fn of(settings: &Settings, known: &Known) -> Self {
        let outcome = |id, label, icon| Outcome {
            id,
            tile: Tile::of(label, String::new(), icon),
        };
        let mut shards = outcome("averageShards", "eco_tower_sim_shards", "diamond");
        shards.tile.label = text_with(
            "eco_tower_sim_shards",
            &[("currency", &settings.currency_name)],
        );
        Self {
            writes: format!("POST {}/tower/simulate", known.api),
            classes: CLASSES
                .into_iter()
                .map(|(id, name)| Segment::of(id, text(name)))
                .collect(),
            class: CLASSES[0].0,
            runs: RUNS
                .into_iter()
                .map(|runs| Segment::of(runs, runs.to_owned()))
                .collect(),
            usual_runs: USUAL_RUNS,
            heats: (0..)
                .zip(HEATS)
                .map(|(at, name): (u32, _)| Heat {
                    bit: 1 << at,
                    name: text(name),
                })
                .collect(),
            results: vec![
                outcome("averageFloor", "eco_tower_sim_average", "bar-chart"),
                outcome("medianFloor", "eco_tower_sim_median", "bar-chart-2"),
                outcome("bestFloor", "eco_tower_sim_best", "crown"),
                outcome("averageRooms", "eco_tower_sim_rooms", "map-pin"),
                shards,
            ],
        }
    }
}
