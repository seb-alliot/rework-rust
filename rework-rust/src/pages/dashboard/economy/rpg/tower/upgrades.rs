//! What the shards of the tower buy for good, a level at a time.
use runique::prelude::serde_json::{self, Value};
use runique::prelude::*;

use super::{
    Tower,
    navigation::{Links, reward_part, reward_parts},
    settings::{Change, Settings, Upgrade},
};
use crate::pages::dashboard::{
    economy::rpg::{Known, figures::Figure},
    shared::{
        discord_text::{Piece, pieces},
        translated_texts::{number, text, text_with},
    },
};

/// The value of `?part=`.
pub const UPGRADES: &str = "upgrades";

/// The bot's own limits.
const MOST: usize = 10;
const LEVELS: (i64, i64) = (1, 20);
const COST: (i64, i64) = (1, 1_000_000);
const COST_GROWTH: (i64, i64) = (0, 300);

/// Those an upgrade can have, with their icon and the most a level can add.
const EFFECTS: [(&str, &str, i64); 8] = [
    ("POTION", "flask-conical", 5),
    ("HEALTH", "heart", 100),
    ("ATTACK", "swords", 100),
    ("DEFENSE", "shield", 100),
    ("SPEED", "zap", 100),
    ("CRIT", "target", 20),
    ("GOLD", "coins", 10_000),
    ("FORTUNE", "sparkles", 10),
];

#[derive(Serialize)]
pub struct Upgrades {
    parts: Links,
    currency_emoji: Vec<Piece>,
    cards: Vec<Card>,
    adds: String,
    /// Why there can't be one more.
    is_full: bool,
    most: String,
    form: Option<Form>,
}

#[derive(Serialize)]
struct Card {
    emoji: Vec<Piece>,
    icon: &'static str,
    name: String,
    summary: String,
    costs: String,
    switch: Change,
    edit: String,
    is_open: bool,
}

#[derive(Serialize)]
struct Form {
    title: String,
    icon: &'static str,
    writes: String,
    /// The settings without the upgrades.
    kept: String,
    /// Those before and after this one, sent as they are: the bot takes the list
    /// whole, in its order.
    before: Vec<Vec<Kept>>,
    after: Vec<Vec<Kept>>,
    id: String,
    is_on: bool,
    effects: Vec<Effect>,
    per_level: i64,
    most_per_level: i64,
    unit: String,
    figures: [Figure; 3],
    /// `{list}` is worked out by the page's script.
    costs: String,
    name: String,
    emoji: String,
    description: String,
    is_presented: bool,
    delete: Option<Delete>,
    closes_to: String,
}

/// A field of an upgrade, in JSON.
#[derive(Serialize)]
struct Kept {
    name: String,
    value: String,
}

#[derive(Serialize)]
struct Effect {
    id: &'static str,
    name: String,
    /// What a level adds, and the most it can.
    unit: String,
    most: i64,
    /// What an upgrade with no name of its own is called.
    usual_name: String,
    is_picked: bool,
}

#[derive(Serialize)]
struct Delete {
    body: String,
    question: String,
}

fn effect_of(id: &str) -> (&'static str, &'static str, i64) {
    let known = EFFECTS.into_iter().find(|(effect, ..)| *effect == id);
    known.unwrap_or(("GOLD", "coins", 10_000))
}

impl Upgrade {
    /// A new one, that no other is named like.
    fn new() -> Self {
        Self {
            id: format!("u{:x}", Utc::now().timestamp_millis()),
            enabled: true,
            name: String::new(),
            emoji: String::new(),
            description: String::new(),
            effect: "ATTACK".to_owned(),
            per_level: 5,
            max_level: 3,
            base_cost: 50,
            cost_growth_percent: 100,
        }
    }

    fn effect(&self) -> String {
        text(&format!(
            "eco_tower_upgrade_effect_{}",
            effect_of(&self.effect).0
        ))
    }

    fn shown_name(&self) -> String {
        if self.name.is_empty() {
            self.effect()
        } else {
            self.name.clone()
        }
    }

    fn cost(&self, level: i64) -> String {
        let growth = 1.0 + self.cost_growth_percent as f64 / 100.0;
        number((self.base_cost as f64 * growth.powi(level as i32)).round() as i64)
    }

    /// Of its first level, and of its last one.
    fn costs(&self) -> String {
        if self.max_level <= 1 {
            self.cost(0)
        } else {
            format!("{} → {}", self.cost(0), self.cost(self.max_level - 1))
        }
    }

    fn kept(&self) -> Vec<Kept> {
        let fields = serde_json::to_value(self).unwrap_or_default();
        let Value::Object(fields) = fields else {
            return Vec::new();
        };
        fields
            .into_iter()
            .map(|(name, value)| Kept {
                name,
                value: value.to_string(),
            })
            .collect()
    }
}

impl Upgrades {
    pub fn of(tower: &Tower, known: &Known) -> Self {
        let settings = &tower.settings;
        let address = reward_part(known.address, UPGRADES);
        let is_full = settings.upgrades.len() >= MOST;
        let edited = known.asked.edit.as_deref().and_then(|id| {
            let is_it = |upgrade: &Upgrade| upgrade.id == id;
            settings.upgrades.iter().position(is_it)
        });
        let form = match (known.may_manage, edited) {
            (false, _) => None,
            (true, Some(at)) => Some(Form::of(Some(at), settings, &address, known)),
            (true, None) => (known.asked.new.is_some() && !is_full)
                .then(|| Form::of(None, settings, &address, known)),
        };
        Self {
            parts: reward_parts(UPGRADES, tower, known.address),
            currency_emoji: pieces(&settings.currency_emoji),
            cards: settings
                .upgrades
                .iter()
                .enumerate()
                .map(|(at, upgrade)| Card {
                    emoji: pieces(&upgrade.emoji),
                    icon: effect_of(&upgrade.effect).1,
                    name: upgrade.shown_name(),
                    summary: text_with(
                        "eco_tower_upgrade_summary",
                        &[
                            ("effect", &upgrade.effect()),
                            ("amount", &number(upgrade.per_level)),
                            ("levels", &upgrade.max_level.to_string()),
                        ],
                    ),
                    costs: upgrade.costs(),
                    switch: settings.change(known.api, upgrade.enabled, |settings| {
                        settings.upgrades[at].enabled = !upgrade.enabled;
                    }),
                    edit: format!("{address}&edit={}", urlencoding::encode(&upgrade.id)),
                    is_open: edited == Some(at),
                })
                .collect(),
            adds: format!("{address}&new=1"),
            is_full,
            most: text_with("eco_tower_upgrades_max", &[("max", &MOST.to_string())]),
            form,
        }
    }
}

impl Form {
    /// `at`: the one that is changed, `None` for a new one.
    fn of(at: Option<usize>, settings: &Settings, address: &str, known: &Known) -> Self {
        let upgrade = at.map_or_else(Upgrade::new, |at| settings.upgrades[at].clone());
        let place = at.unwrap_or(settings.upgrades.len());
        let effect = upgrade.effect.as_str();
        let unit = |id: &str| text(&format!("eco_tower_upgrade_unit_{id}"));
        let (id, icon, most_per_level) = effect_of(effect);
        Self {
            title: upgrade.shown_name(),
            icon,
            writes: Settings::writes(known.api),
            kept: settings.with(|settings| settings.upgrades.clear()),
            before: settings.upgrades[..place]
                .iter()
                .map(Upgrade::kept)
                .collect(),
            after: settings
                .upgrades
                .iter()
                .skip(place + 1)
                .map(Upgrade::kept)
                .collect(),
            is_on: upgrade.enabled,
            effects: EFFECTS
                .into_iter()
                .map(|(id, _, most)| {
                    let name = text(&format!("eco_tower_upgrade_effect_{id}"));
                    Effect {
                        id,
                        unit: unit(id),
                        most,
                        usual_name: text_with(
                            "eco_tower_upgrade_name_placeholder",
                            &[("name", &name)],
                        ),
                        name,
                        is_picked: id == effect,
                    }
                })
                .collect(),
            per_level: upgrade.per_level,
            most_per_level,
            unit: unit(id),
            figures: [
                Figure::of(
                    "maxLevel",
                    "eco_tower_upgrade_max_level",
                    upgrade.max_level,
                    LEVELS,
                ),
                Figure::labelled(
                    "baseCost",
                    text_with(
                        "eco_tower_upgrade_base_cost",
                        &[("currency", &settings.currency_name)],
                    ),
                    upgrade.base_cost,
                    COST,
                ),
                Figure::of(
                    "costGrowthPercent",
                    "eco_tower_upgrade_growth",
                    upgrade.cost_growth_percent,
                    COST_GROWTH,
                )
                .hinted("eco_tower_upgrade_growth_hint"),
            ],
            costs: text("eco_tower_upgrade_costs"),
            is_presented: !upgrade.name.is_empty()
                || !upgrade.emoji.is_empty()
                || !upgrade.description.is_empty(),
            delete: at.map(|at| Delete {
                body: settings.with(|settings| {
                    settings.upgrades.remove(at);
                }),
                question: format!(
                    "{}\n\n{}",
                    text_with(
                        "eco_tower_upgrade_delete_confirm",
                        &[("name", &upgrade.shown_name())],
                    ),
                    text("eco_tower_upgrade_delete_confirm_desc")
                ),
            }),
            closes_to: address.to_owned(),
            id: upgrade.id,
            name: upgrade.name,
            emoji: upgrade.emoji,
            description: upgrade.description,
        }
    }
}
