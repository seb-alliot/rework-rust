//! What the shards of the tower buy for good, a level at a time. They are written with
//! the other settings of the tower: the page's script adds them and takes them away.
use std::borrow::Cow;

use runique::prelude::*;

use super::{
    Tower,
    navigation::{Links, reward_parts},
    settings::Upgrade,
};
use crate::Known;
use guild_economy::formulaires::MOST_UPGRADES;
use tools::{
    discord::discord_text::{Piece, pieces},
    writing::translated_texts::{number, text, text_with},
};

/// The value of `?part=`.
pub const UPGRADES: &str = "upgrades";

/// Where the line of a new one has its number.
const NEXT: &str = "__at__";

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

/// What the page's script works out again as they are written is filled there: `{name}`,
/// `{list}`, `{effect}`…
#[derive(Serialize)]
pub struct Upgrades<'a> {
    parts: Links,
    currency_emoji: Vec<Piece>,
    effects: Vec<Effect>,
    lines: Vec<Line<'a>>,
    /// One more, which the script draws.
    fresh: Line<'a>,
    most: usize,
    /// Why there can't be one more.
    full: String,
    summary: String,
    base_cost: String,
    costs: String,
    question: String,
}

#[derive(Serialize)]
struct Effect {
    id: &'static str,
    icon: &'static str,
    name: String,
    /// What a level adds, and the most it can.
    unit: String,
    most: i64,
    /// What an upgrade with no name of its own is called.
    usual_name: String,
}

/// One of them: its row, and its fields beside the list.
#[derive(Serialize)]
struct Line<'a> {
    at: String,
    /// The one of the address.
    is_open: bool,
    is_presented: bool,
    icon: &'static str,
    /// Its emoji as it is shown.
    shown_emoji: Vec<Piece>,
    title: String,
    summary: String,
    range: String,
    unit: String,
    most_per_level: i64,
    upgrade: Cow<'a, Upgrade>,
}

fn effect_of(id: &str) -> (&'static str, &'static str, i64) {
    let known = EFFECTS.into_iter().find(|(effect, ..)| *effect == id);
    known.unwrap_or(("GOLD", "coins", 10_000))
}

impl Upgrade {
    /// A new one: the script names it.
    fn new() -> Self {
        Self {
            id: String::new(),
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
}

impl<'a> Upgrades<'a> {
    pub fn of(tower: &'a Tower, known: &Known) -> Self {
        let settings = &tower.settings;
        let opened = known.asked.edit.as_deref();
        let lines = settings.upgrades.iter().enumerate().map(|(at, upgrade)| {
            let is_open = opened == Some(upgrade.id.as_str());
            Line::of(at.to_string(), Cow::Borrowed(upgrade), is_open)
        });
        Self {
            parts: reward_parts(UPGRADES, tower, known.address),
            currency_emoji: pieces(&settings.currency_emoji),
            effects: EFFECTS.into_iter().map(Effect::of).collect(),
            lines: lines.collect(),
            fresh: Line::of(NEXT.to_owned(), Cow::Owned(Upgrade::new()), false),
            most: MOST_UPGRADES,
            full: text_with(
                "eco_tower_upgrades_max",
                &[("max", &MOST_UPGRADES.to_string())],
            ),
            summary: text("eco_tower_upgrade_summary"),
            base_cost: text_with(
                "eco_tower_upgrade_base_cost",
                &[("currency", &settings.currency_name)],
            ),
            costs: text("eco_tower_upgrade_costs"),
            question: format!(
                "{}\n\n{}",
                text("eco_tower_upgrade_delete_confirm"),
                text("eco_tower_upgrade_delete_confirm_desc")
            ),
        }
    }
}

impl Effect {
    fn of((id, icon, most): (&'static str, &'static str, i64)) -> Self {
        let name = text(&format!("eco_tower_upgrade_effect_{id}"));
        Self {
            id,
            icon,
            unit: unit_of(id),
            most,
            usual_name: text_with("eco_tower_upgrade_name_placeholder", &[("name", &name)]),
            name,
        }
    }
}

fn unit_of(effect: &str) -> String {
    text(&format!("eco_tower_upgrade_unit_{effect}"))
}

impl<'a> Line<'a> {
    fn of(at: String, upgrade: Cow<'a, Upgrade>, is_open: bool) -> Self {
        let (effect, icon, most_per_level) = effect_of(&upgrade.effect);
        Self {
            at,
            is_open,
            is_presented: !upgrade.name.is_empty()
                || !upgrade.emoji.is_empty()
                || !upgrade.description.is_empty(),
            icon,
            shown_emoji: pieces(&upgrade.emoji),
            title: upgrade.shown_name(),
            summary: text_with(
                "eco_tower_upgrade_summary",
                &[
                    ("effect", &upgrade.effect()),
                    ("amount", &number(upgrade.per_level)),
                    ("levels", &upgrade.max_level.to_string()),
                ],
            ),
            range: upgrade.costs(),
            unit: unit_of(effect),
            most_per_level,
            upgrade,
        }
    }
}
