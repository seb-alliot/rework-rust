//! How hard a part of the game is: picking a level writes again what the server
//! has.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use crate::pages::dashboard::shared::translated_texts::{text, text_with};

/// How much a level changes each thing, in percent of the usual one: the bot
/// applies the same (`rpgDifficultyPolicy.ts`).
pub struct Level {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    icon: &'static str,
    pub health: i64,
    pub attack: i64,
    pub defense: i64,
    pub speed: i64,
    pub xp: i64,
    pub coins: i64,
    pub loot: i64,
    pub respawn: i64,
    pub prices: i64,
}

static LEVELS: [Level; 3] = [
    Level {
        id: "EASY",
        name: "eco_bestiary_difficulty_easy",
        description: "eco_bestiary_difficulty_easy_desc",
        icon: "shield",
        health: -35,
        attack: -30,
        defense: -40,
        speed: -10,
        xp: -10,
        coins: -10,
        loot: 25,
        respawn: -30,
        prices: -20,
    },
    Level {
        id: "NORMAL",
        name: "eco_bestiary_difficulty_normal",
        description: "eco_bestiary_difficulty_normal_desc",
        icon: "star",
        health: 0,
        attack: 0,
        defense: 0,
        speed: 0,
        xp: 0,
        coins: 0,
        loot: 0,
        respawn: 0,
        prices: 0,
    },
    Level {
        id: "HARD",
        name: "eco_bestiary_difficulty_hard",
        description: "eco_bestiary_difficulty_hard_desc",
        icon: "alert-triangle",
        health: 60,
        attack: 35,
        defense: 50,
        speed: 10,
        xp: 40,
        coins: 35,
        loot: -20,
        respawn: 50,
        prices: 25,
    },
];
const USUAL: usize = 1;

/// The level `id`, the usual one when it is unknown.
pub fn level(id: &str) -> &'static Level {
    LEVELS
        .iter()
        .find(|level| level.id == id)
        .unwrap_or(&LEVELS[USUAL])
}

/// A part of the game, and what the bot is asked to change it.
pub struct Scale<'a> {
    pub writes: String,
    /// Sent with the level picked.
    pub sent: Value,
    pub saved: &'a str,
    pub advised: Option<&'a str>,
    /// Why; empty without an advice.
    pub advice: String,
    /// For `components/economy/difficulties.js`: `explains`, `count`, `row`,
    /// `protected` and `untouched`.
    pub texts: Value,
}

/// What a level does there.
pub struct Effect {
    pub effect: String,
    /// `ATK +35 %`…
    pub changes: Vec<String>,
    /// What to answer before it is applied.
    pub question: String,
}

/// As `components/economy/difficulties.html` takes them.
#[derive(Serialize)]
pub struct Difficulties {
    writes: String,
    sent: String,
    current: String,
    advice: String,
    levels: Vec<Difficulty>,
    texts: String,
}

#[derive(Serialize)]
struct Difficulty {
    id: &'static str,
    label: String,
    icon: &'static str,
    effect: String,
    changes: Vec<String>,
    question: String,
    is_picked: bool,
    is_advised: bool,
}

impl Difficulties {
    pub fn of(scale: Scale, effect_of: impl Fn(&Level) -> Effect) -> Self {
        let picked = level(scale.saved);
        Self {
            writes: scale.writes,
            sent: scale.sent.to_string(),
            current: text_with(
                "eco_bestiary_difficulty_current",
                &[("difficulty", &text(picked.name))],
            ),
            advice: scale.advice,
            levels: LEVELS
                .iter()
                .map(|level| {
                    let Effect {
                        effect,
                        changes,
                        question,
                    } = effect_of(level);
                    Difficulty {
                        id: level.id,
                        label: text(level.name),
                        icon: level.icon,
                        effect,
                        changes,
                        question,
                        is_picked: level.id == picked.id,
                        is_advised: scale.advised == Some(level.id) && level.id != picked.id,
                    }
                })
                .collect(),
            texts: scale.texts.to_string(),
        }
    }
}
