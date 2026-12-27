//! The rules of the game a server sets, a card by theme: notches that each set several of
//! them at once, and the fields themselves.
mod themes;

use std::collections::BTreeMap;

use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use self::themes::THEMES;
use super::Known;
use guild_economy::game_settings::rules;
use tools::writing::translated_texts::text;

/// The names of the notches, the same everywhere.
const STEPS: [&str; 5] = [
    "eco_rules_step_1",
    "eco_rules_step_2",
    "eco_rules_step_3",
    "eco_rules_step_4",
    "eco_rules_step_5",
];

const RARITIES: [(&str, &str); 5] = [
    ("COMMON", "eco_rules_fish_common"),
    ("UNCOMMON", "eco_rules_fish_uncommon"),
    ("RARE", "eco_rules_fish_rare"),
    ("EPIC", "eco_rules_fish_epic"),
    ("LEGENDARY", "eco_rules_fish_legendary"),
];

struct Theme {
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    /// What closes it in the game, its label and what it does.
    switch: Option<(&'static str, &'static str, &'static str)>,
    scales: &'static [Scale],
    /// The name of each, its label and its hint.
    fields: &'static [(&'static str, &'static str, &'static str)],
    preview: &'static str,
    is_folded: bool,
}

/// Its label, then what each of its notches sets, by field: the third one holds the usual
/// values.
type Scale = (&'static str, &'static [(&'static str, [i32; 5])]);

/// As `rpg_rules` of `components/rpg/game_rules.html` takes it.
#[derive(Serialize)]
pub struct RulesTab {
    saves: String,
    steps: Vec<String>,
    cards: Vec<Card>,
}

#[derive(Serialize)]
struct Card {
    id: &'static str,
    icon: &'static str,
    title: String,
    hint: String,
    toggle: Option<Toggle>,
    scales: Vec<ShownScale>,
    fields: Vec<Field>,
    preview: &'static str,
    preview_names: BTreeMap<&'static str, String>,
    folded: bool,
}

#[derive(Serialize)]
struct Toggle {
    name: &'static str,
    label: String,
    is_on: bool,
}

#[derive(Serialize)]
struct ShownScale {
    label: String,
    /// What each notch sets.
    steps: Vec<BTreeMap<&'static str, i32>>,
}

#[derive(Serialize)]
struct Field {
    name: &'static str,
    label: String,
    hint: String,
    min: i32,
    max: i32,
    value: i64,
    usual: i32,
    /// No notch sets it.
    is_extra: bool,
}

impl RulesTab {
    pub(super) fn of(known: &Known) -> Self {
        let saved = &known.config.others;
        Self {
            saves: format!("{}/rules/save", known.home),
            steps: STEPS.into_iter().map(text).collect(),
            cards: THEMES.iter().map(|theme| Card::of(theme, saved)).collect(),
        }
    }
}

impl Card {
    fn of(theme: &Theme, saved: &Map<String, Value>) -> Self {
        let toggle = theme.switch.map(|(name, label, _)| Toggle {
            name,
            label: text(label),
            is_on: saved.get(name).and_then(Value::as_bool).unwrap_or(true),
        });
        let fields = theme.fields.iter();
        let names = RARITIES.iter().filter(|_| theme.preview == "fishing");
        Self {
            id: theme.id,
            icon: theme.icon,
            title: text(theme.title),
            hint: theme
                .switch
                .map(|(.., hint)| text(hint))
                .unwrap_or_default(),
            toggle,
            scales: theme.scales.iter().map(ShownScale::of).collect(),
            fields: fields
                .filter_map(|&(name, label, hint)| Field::of(theme, name, [label, hint], saved))
                .collect(),
            preview: theme.preview,
            preview_names: names.map(|&(rarity, name)| (rarity, text(name))).collect(),
            folded: theme.is_folded,
        }
    }
}

impl ShownScale {
    fn of((label, sets): &Scale) -> Self {
        let set_by = |step: usize| sets.iter().map(move |(name, values)| (*name, values[step]));
        Self {
            label: text(label),
            steps: (0..STEPS.len())
                .map(|step| set_by(step).collect())
                .collect(),
        }
    }
}

impl Field {
    fn of(
        theme: &Theme,
        name: &'static str,
        [label, hint]: [&str; 2],
        saved: &Map<String, Value>,
    ) -> Option<Self> {
        let rule = rules::find(name)?;
        let mut on_notches = theme.scales.iter().flat_map(|(_, sets)| *sets);
        Some(Self {
            name,
            label: text(label),
            hint: text(hint),
            min: rule.least,
            max: rule.most,
            value: saved
                .get(name)
                .and_then(Value::as_i64)
                .unwrap_or_else(|| rule.usual.into()),
            usual: rule.usual,
            is_extra: !on_notches.any(|(set, _)| *set == name),
        })
    }
}
