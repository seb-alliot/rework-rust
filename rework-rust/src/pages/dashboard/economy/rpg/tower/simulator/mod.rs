//! Climbs played by a machine, to see how hard the tower is.
mod climbs;

use runique::prelude::*;

use super::settings::Settings;
use crate::Known;
use tools::{forms::shown_choices::Segment, writing::translated_texts::text};

pub use climbs::draw as draw_climbs;

const CLASSES: [(&str, &str); 3] = [
    ("WARRIOR", "eco_tower_sim_class_warrior"),
    ("RANGER", "eco_tower_sim_class_ranger"),
    ("MAGE", "eco_tower_sim_class_mage"),
];
const RUNS: [&str; 4] = ["25", "50", "100", "200"];
const USUAL_RUNS: &str = "50";

/// In the order of `guild_rpg::tower::choices::Heat`: each one is a bit of what is sent.
const HEATS: [&str; 4] = [
    "eco_tower_sim_heat_ferocious",
    "eco_tower_sim_heat_famine",
    "eco_tower_sim_heat_greed",
    "eco_tower_sim_heat_dry",
];

#[derive(Serialize)]
pub struct Simulator {
    address: String,
    /// The name of what the climbs earn, sent back with them.
    currency: String,
    classes: Vec<Segment>,
    class: &'static str,
    runs: Vec<Segment>,
    usual_runs: &'static str,
    heats: Vec<Heat>,
}

#[derive(Serialize)]
struct Heat {
    bit: u32,
    name: String,
}

impl Simulator {
    pub fn of(settings: &Settings, known: &Known) -> Self {
        Self {
            address: format!("{}/tower-simulation/save", known.home),
            currency: settings.currency_name.clone(),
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
        }
    }
}
