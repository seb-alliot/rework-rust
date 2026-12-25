//! The way in: a few settings ready to use, and where the levels are announced.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::announcements;
use crate::{
    answer::Config,
    level_curve::{USUAL, Values},
};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_leveling::formulaires::LevelPreset;
use tools::{
    forms::form_choices,
    page::page_links::link_to,
    writing::translated_texts::{number, text, text_with},
};

struct Preset {
    id: &'static str,
    icon: &'static str,
    name: &'static str,
    description: &'static str,
    /// The notches of the gains, of the pace and of the steepness.
    steps: [usize; 3],
    max_level: i64,
}

const PRESETS: [Preset; 5] = [
    Preset {
        id: "basic",
        icon: "star",
        name: "lv_preset_basic_name",
        description: "lv_preset_basic_desc",
        steps: [3, 3, 3],
        max_level: USUAL.max_level,
    },
    Preset {
        id: "fast",
        icon: "zap",
        name: "lv_preset_fast_name",
        description: "lv_preset_fast_desc",
        steps: [5, 2, 2],
        max_level: 0,
    },
    Preset {
        id: "progressive",
        icon: "trending-up",
        name: "lv_preset_progressive_name",
        description: "lv_preset_progressive_desc",
        steps: [3, 3, 4],
        max_level: 0,
    },
    Preset {
        id: "prestige",
        icon: "crown",
        name: "lv_preset_prestige_name",
        description: "lv_preset_prestige_desc",
        steps: [4, 2, 3],
        max_level: 100,
    },
    Preset {
        id: "marathon",
        icon: "flame",
        name: "lv_preset_marathon_name",
        description: "lv_preset_marathon_desc",
        steps: [3, 4, 5],
        max_level: 0,
    },
];
/// What the preset `id` sets.
pub fn settings_of(id: &str) -> Option<Map<String, Value>> {
    let preset = PRESETS.iter().find(|preset| preset.id == id)?;
    let Values { gains, curve } = preset.values();
    let settings = [
        ("xpMin", json!(gains.xp_min)),
        ("xpMax", json!(gains.xp_max)),
        ("cooldownSeconds", json!(gains.cooldown_seconds)),
        ("vocalXpPerMin", json!(gains.vocal_xp_per_min)),
        ("curveBaseXp", json!(curve.base_xp)),
        ("curveLinearXp", json!(curve.linear_xp)),
        ("curveExponent", json!(curve.exponent)),
        ("maxLevel", json!(curve.max_level)),
    ];
    Some(
        settings
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    )
}

impl Preset {
    fn values(&self) -> Values {
        let [gains, pace, steepness] = self.steps;
        Values::at(gains, pace, steepness, self.max_level)
    }
}

/// The safe choice of a server that starts.
const RECOMMENDED: &str = "basic";

/// The level shown on each card.
const SAMPLE_LEVEL: i64 = 10;

#[derive(Serialize)]
pub struct Presets {
    form: LevelPreset,
    cards: Vec<Card>,
    /// The server's own settings, when they are none of the presets.
    custom: Option<Shown>,
    /// The detailed settings.
    detail: String,
    channel: LevelUpChannel,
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
    ceiling: String,
}

#[derive(Serialize)]
pub struct LevelUpChannel {
    said: String,
    /// The tab where it is changed, once there is one.
    changes: Option<String>,
    changes_label: String,
    may_create: bool,
}

pub async fn load(visit: &Visit, config: &Config, request: &Page) -> Presets {
    let saved = Values::of(config);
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
    Presets {
        form: request.form(LevelPreset::NAME),
        custom: is_custom.then(|| Shown::of(&saved)),
        cards,
        detail: link_to(id, "/leveling/gains"),
        channel: LevelUpChannel::load(visit, config).await,
    }
}

impl Shown {
    fn of(values: &Values) -> Self {
        let Values { gains, curve } = values;
        // Reached when the level before is left.
        let sample = curve.xp_for(SAMPLE_LEVEL - 1);
        Self {
            tiles: [
                (
                    "lv_gains_tile_message",
                    format!("{} – {}", gains.xp_min, gains.xp_max),
                ),
                (
                    "lv_gains_tile_cooldown",
                    format!("{} s", gains.cooldown_seconds),
                ),
                (
                    "lv_gains_tile_hourly",
                    format!("≈ {}", number(gains.by_hour())),
                ),
                ("lv_presets_tile_level_10", format!("{} XP", number(sample))),
            ]
            .into_iter()
            .map(|(label, value)| (text(label), value))
            .collect(),
            ceiling: if curve.max_level > 0 {
                text_with(
                    "lv_presets_max_level",
                    &[("level", &curve.max_level.to_string())],
                )
            } else {
                text("lv_presets_no_max_level")
            },
        }
    }
}

impl LevelUpChannel {
    pub async fn load(visit: &Visit, config: &Config) -> Self {
        let channels = server_choices::writable_channels(visit).await;
        let place = announcements::place_of(config, channels.as_deref());
        let is_set = place == announcements::Place::Channel;
        Self {
            said: match place {
                announcements::Place::Origin => text("lv_setup_channel_desc"),
                announcements::Place::Private => text("lv_setup_channel_dm"),
                announcements::Place::Gone => text("lv_setup_channel_missing"),
                announcements::Place::Channel => {
                    let id = config.level_up_channel_id.as_deref().unwrap_or_default();
                    let channels = channels.as_deref().unwrap_or_default();
                    text_with(
                        "lv_setup_channel_done",
                        &[("channel", &form_choices::channel_name(id, channels))],
                    )
                }
            },
            changes: is_set.then(|| link_to(visit.guild_id(), "/leveling/annonces")),
            changes_label: text_with(
                "lv_setup_channel_change",
                &[("tab", &text("lv_tab_announcements"))],
            ),
            may_create: place.may_create(),
        }
    }
}
