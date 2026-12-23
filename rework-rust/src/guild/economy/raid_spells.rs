//! The spells of the raid bosses: those the game offers, and those written on
//! a boss, read again as the bot reads them (`rpgRaidPolicy.ts`).
use runique::prelude::serde_json::{self, Value, json};

use crate::common::sent_values::{clamped, number, text};

/// The spells a boss may be given (`RAID_SPELLS` of `rpgRaidContent.ts`).
pub(super) fn offered() -> Value {
    json!([
        {
            "id": "crushing_blow",
            "name": "Frappe écrasante",
            "emoji": "💥",
            "icon": "AlertTriangle",
            "description": "Un coup massif à 190 % de dégâts.",
            "cooldownTurns": 3,
            "effect": { "damageMultiplier": 1.9 },
        },
        {
            "id": "armor_breaker",
            "name": "Brise-armure",
            "emoji": "🪓",
            "icon": "Unlock",
            "description": "Ignore 60 % de votre défense.",
            "cooldownTurns": 4,
            "effect": { "damageMultiplier": 1.4, "armorPiercing": 0.6 },
        },
        {
            "id": "devouring_maw",
            "name": "Gueule dévorante",
            "emoji": "🩸",
            "icon": "Heart",
            "description": "Rend au boss la moitié des dégâts infligés.",
            "cooldownTurns": 5,
            "effect": { "damageMultiplier": 1.2, "lifesteal": 0.5 },
        },
        {
            "id": "stone_carapace",
            "name": "Carapace de pierre",
            "emoji": "🪨",
            "icon": "Pillar",
            "description": "Le boss ne frappe pas et triple sa défense pendant deux tours.",
            "cooldownTurns": 5,
            "effect": { "damageMultiplier": 0, "defenseMultiplier": 3, "durationTurns": 2 },
        },
        {
            "id": "terrifying_roar",
            "name": "Rugissement terrifiant",
            "emoji": "📢",
            "icon": "Bell",
            "description": "Vous perdez votre tour suivant.",
            "cooldownTurns": 6,
            "effect": { "damageMultiplier": 0, "stunNextTurn": true },
        },
        {
            "id": "burning_scales",
            "name": "Écailles brûlantes",
            "emoji": "🔥",
            "icon": "Sun",
            "description": "Renvoie un quart des dégâts reçus pendant trois tours.",
            "cooldownTurns": 6,
            "effect": { "damageMultiplier": 0, "thorns": 0.25, "durationTurns": 3 },
        },
        {
            "id": "frenzy",
            "name": "Frénésie",
            "emoji": "😤",
            "icon": "Sparkles",
            "description": "À mi-réserve, le boss frappe plus fort et encaisse mieux pendant trois tours.",
            "cooldownTurns": 5,
            "triggerBelowHealth": 0.5,
            "effect": { "damageMultiplier": 1.5, "damageReduction": 0.3, "durationTurns": 3 },
        },
        {
            "id": "last_breath",
            "name": "Souffle d'agonie",
            "emoji": "☄️",
            "icon": "Ghost",
            "description": "Sous un quart de réserve, un souffle à 260 % de dégâts.",
            "cooldownTurns": 4,
            "triggerBelowHealth": 0.25,
            "effect": { "damageMultiplier": 2.6, "armorPiercing": 0.3 },
        },
    ])
}

/// A number as JavaScript writes it: a whole one without decimals.
fn written(number: f64) -> Value {
    if number.fract() == 0.0 {
        json!(number as i64)
    } else {
        json!(number)
    }
}

/// The spells written on a boss, without those that can't be read.
pub(super) fn of_boss(stored: &Value) -> Vec<Value> {
    // Older rows hold the list as text.
    let unwrapped = match stored {
        Value::String(text) => serde_json::from_str(text).unwrap_or_default(),
        other => other.clone(),
    };
    let spells = unwrapped.as_array();
    spells.into_iter().flatten().filter_map(spell).collect()
}

fn spell(stored: &Value) -> Option<Value> {
    let id = text(stored.get("id"));
    let effect = stored.get("effect")?;
    if id.is_empty() || !(effect.is_object() || effect.is_array()) {
        return None;
    }
    let or = |key: &str, usual: &str| {
        let sent = text(stored.get(key));
        let read = if sent.is_empty() { usual } else { sent };
        read.to_string()
    };
    let share = |key: &str| written(number(effect.get(key)).unwrap_or(0.0).clamp(0.0, 1.0));
    // Zero counts as nothing written.
    let times = |key: &str, usual: f64| {
        let sent = number(effect.get(key)).filter(|times| *times != 0.0);
        written(sent.unwrap_or(usual).clamp(0.0, 10.0))
    };
    let mut spell = json!({
        "id": id,
        "name": or("name", id),
        "emoji": or("emoji", "✨"),
        "icon": or("icon", "Sparkles"),
        "description": text(stored.get("description")),
        "cooldownTurns": clamped(stored.get("cooldownTurns"), 0..=20, 3),
        "effect": {
            "damageMultiplier": times("damageMultiplier", 0.0),
            "armorPiercing": share("armorPiercing"),
            "lifesteal": share("lifesteal"),
            "damageReduction": share("damageReduction"),
            "thorns": share("thorns"),
            "defenseMultiplier": times("defenseMultiplier", 1.0),
            "stunNextTurn": effect.get("stunNextTurn") == Some(&Value::Bool(true)),
            "durationTurns": clamped(effect.get("durationTurns"), 1..=10, 1),
        },
    });
    if let Some(threshold) = stored.get("triggerBelowHealth").and_then(Value::as_f64) {
        spell["triggerBelowHealth"] = written(threshold.clamp(0.0, 1.0));
    }
    Some(spell)
}
