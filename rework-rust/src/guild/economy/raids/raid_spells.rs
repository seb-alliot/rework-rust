//! The spells of the raid bosses: those the game offers, and those written on
//! a boss, read again as the bot reads them (`rpgRaidPolicy.ts`).
use runique::prelude::serde_json::{self, Value, json};

pub(crate) use crate::formulaires::adventure::raid_spells::spell_choices;
use base::common::web::sent_values::{clamped, number, text};

/// A number as JavaScript writes it: a whole one without decimals.
fn number_as_json(number: f64) -> Value {
    if number.fract() == 0.0 {
        json!(number as i64)
    } else {
        json!(number)
    }
}

/// The spells written on a boss, without those that can't be read.
pub(crate) fn of_boss(stored: &Value) -> Vec<Value> {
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
    let share = |key: &str| number_as_json(number(effect.get(key)).unwrap_or(0.0).clamp(0.0, 1.0));
    // Zero counts as nothing written.
    let times = |key: &str, usual: f64| {
        let sent = number(effect.get(key)).filter(|times| *times != 0.0);
        number_as_json(sent.unwrap_or(usual).clamp(0.0, 10.0))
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
        spell["triggerBelowHealth"] = number_as_json(threshold.clamp(0.0, 1.0));
    }
    Some(spell)
}
