//! The way in: a few settings ready to use, and whether the tiers have their
//! roles.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::tier_roles;
use crate::{
    answer::Overview,
    ladder_curve::{Curve, GAIN_STEPS, PACE_STEPS, STEEPNESS_STEPS, Values},
};
use dashboard_frame::visit::member_visit::Visit;
use guild_prestige::formulaires::RankingPreset;
use tools::{
    forms::form_choices::Choice,
    page::page_links::link_to,
    writing::translated_texts::{number, text, text_with},
};

struct Preset {
    id: &'static str,
    icon: &'static str,
    name: &'static str,
    description: &'static str,
    /// The notches of the gains, of the width and of the steepness.
    steps: [usize; 3],
    tier_count: i64,
    divisions: i64,
    decays: bool,
}

const PRESETS: [Preset; 5] = [
    Preset {
        id: "classic",
        icon: "shield",
        name: "prg_preset_classic_name",
        description: "prg_preset_classic_desc",
        steps: [3, 3, 3],
        tier_count: 19,
        divisions: 3,
        decays: false,
    },
    Preset {
        id: "sprint",
        icon: "zap",
        name: "prg_preset_sprint_name",
        description: "prg_preset_sprint_desc",
        steps: [5, 2, 2],
        tier_count: 12,
        divisions: 3,
        decays: false,
    },
    Preset {
        id: "esport",
        icon: "crown",
        name: "prg_preset_esport_name",
        description: "prg_preset_esport_desc",
        steps: [3, 3, 4],
        tier_count: 19,
        divisions: 3,
        decays: true,
    },
    Preset {
        id: "compact",
        icon: "graduation-cap",
        name: "prg_preset_compact_name",
        description: "prg_preset_compact_desc",
        steps: [3, 4, 3],
        tier_count: 6,
        divisions: 1,
        decays: false,
    },
    Preset {
        id: "marathon",
        icon: "flame",
        name: "prg_preset_marathon_name",
        description: "prg_preset_marathon_desc",
        steps: [2, 5, 5],
        tier_count: 24,
        divisions: 3,
        decays: true,
    },
];
/// What the preset `id` sets.
pub fn settings_of(id: &str) -> Option<Map<String, Value>> {
    let preset = PRESETS.iter().find(|preset| preset.id == id)?;
    Some(preset.values().settings())
}

/// The safe choice of a server that starts.
const RECOMMENDED: &str = "classic";

impl Preset {
    fn values(&self) -> Values {
        let [gains, pace, steepness] = self.steps;
        let (rp_per_xp, reaction_rp, reaction_daily_cap, daily_rp_cap) = GAIN_STEPS[gains - 1];
        Values {
            rp_per_xp,
            reaction_rp,
            reaction_daily_cap,
            daily_rp_cap,
            curve: Curve {
                tier_count: self.tier_count,
                base_rp: PACE_STEPS[pace - 1],
                exponent: STEEPNESS_STEPS[steepness - 1],
                divisions: self.divisions,
            },
            decay_enabled: self.decays,
            streak_enabled: true,
        }
    }
}

#[derive(Serialize)]
pub struct Home {
    cards: Vec<Card>,
    /// The server's own settings, when they are none of the presets.
    custom: Option<Shown>,
    /// The detailed settings.
    detail: String,
    form: RankingPreset,
    /// Whether each tier has its role, and where they are set.
    roles_said: String,
    ladder: String,
}

#[derive(Serialize)]
struct Card {
    id: &'static str,
    icon: &'static str,
    name: String,
    description: String,
    is_recommended: bool,
    /// It is the one the server has.
    is_active: bool,
    shown: Shown,
}

/// The figures of a card.
#[derive(Serialize)]
struct Shown {
    tiles: Vec<(String, String)>,
    divisions: String,
}

pub fn load(visit: &Visit, overview: &Overview, roles: Option<&[Choice]>, request: &Page) -> Home {
    let saved = Values::of(&overview.config);
    let cards: Vec<Card> = PRESETS
        .iter()
        .map(|preset| {
            let values = preset.values();
            Card {
                id: preset.id,
                icon: preset.icon,
                name: text(preset.name),
                description: text(preset.description),
                is_recommended: preset.id == RECOMMENDED,
                is_active: values == saved,
                shown: Shown::of(&values),
            }
        })
        .collect();
    let is_custom = !cards.iter().any(|card| card.is_active);
    let id = visit.guild_id();
    let bare = tier_roles::bare_tiers(overview, roles);
    Home {
        custom: is_custom.then(|| Shown::of(&saved)),
        cards,
        detail: link_to(id, "/prestige/gains"),
        form: request.form(RankingPreset::NAME),
        roles_said: if bare == 0 {
            text_with(
                "prg_setup_roles_done",
                &[("count", &overview.ladder.len().to_string())],
            )
        } else {
            text_with("prg_setup_roles_desc", &[("count", &bare.to_string())])
        },
        ladder: link_to(id, "/prestige/echelle"),
    }
}

impl Values {
    fn settings(&self) -> Map<String, Value> {
        let curve = &self.curve;
        [
            ("rpPerXp", json!(self.rp_per_xp)),
            ("reactionRp", json!(self.reaction_rp)),
            ("reactionDailyCap", json!(self.reaction_daily_cap)),
            ("dailyRpCap", json!(self.daily_rp_cap)),
            ("ladderTierCount", json!(curve.tier_count)),
            ("ladderBaseRp", json!(curve.base_rp)),
            ("ladderExponent", json!(curve.exponent)),
            ("ladderDivisions", json!(curve.divisions)),
            ("decayEnabled", json!(self.decay_enabled)),
            ("streakEnabled", json!(self.streak_enabled)),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect()
    }
}

impl Shown {
    fn of(values: &Values) -> Self {
        let curve = values.curve;
        let decay = if values.decay_enabled {
            "prg_tile_decay_on"
        } else {
            "prg_tile_decay_off"
        };
        Self {
            tiles: vec![
                (text("prg_tile_rp_per_xp"), format!("×{}", values.rp_per_xp)),
                (text("prg_tile_tiers"), curve.tier_count.to_string()),
                (
                    text("prg_tile_apex"),
                    format!("{} RP", number(curve.apex())),
                ),
                (text("prg_tile_decay"), text(decay)),
            ],
            divisions: if curve.divisions > 1 {
                text_with(
                    "prg_presets_divisions",
                    &[("count", &curve.divisions.to_string())],
                )
            } else {
                text("prg_presets_no_divisions")
            },
        }
    }
}
