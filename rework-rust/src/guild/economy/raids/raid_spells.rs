//! The spells of the raid bosses: those the game offers, and those written on
//! a boss, read again as the bot reads them (`rpgRaidPolicy.ts`).
use runique::prelude::serde_json::{self, Value};

use crate::formulaires::adventure::raid_spells::{Number, RaidSpell, SpellEffect};
use base_writing::sent_values::{clamped, number, text};

/// The spells written on a boss, without those that can't be read.
pub(crate) fn of_boss(stored: &Value) -> Vec<RaidSpell<String>> {
    // Older rows hold the list as text.
    let parsed: Value;
    let list = match stored {
        Value::String(text) => {
            parsed = serde_json::from_str(text).unwrap_or_default();
            &parsed
        }
        other => other,
    };
    let spells = list.as_array();
    spells.into_iter().flatten().filter_map(spell).collect()
}

fn spell(stored: &Value) -> Option<RaidSpell<String>> {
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
    let share = |key: &str| {
        Some(Number::from(
            number(effect.get(key)).unwrap_or(0.0).clamp(0.0, 1.0),
        ))
    };
    // Zero counts as nothing written.
    let times = |key: &str, usual: f64| {
        let sent = number(effect.get(key)).filter(|times| *times != 0.0);
        Number::from(sent.unwrap_or(usual).clamp(0.0, 10.0))
    };
    let threshold = stored.get("triggerBelowHealth").and_then(Value::as_f64);
    Some(RaidSpell {
        id: id.to_string(),
        name: or("name", id),
        emoji: or("emoji", "✨"),
        icon: or("icon", "Sparkles"),
        description: text(stored.get("description")).to_string(),
        cooldown_turns: clamped(stored.get("cooldownTurns"), 0..=20, 3),
        trigger_below_health: threshold.map(|share| Number::from(share.clamp(0.0, 1.0))),
        effect: SpellEffect {
            damage_multiplier: times("damageMultiplier", 0.0),
            armor_piercing: share("armorPiercing"),
            lifesteal: share("lifesteal"),
            damage_reduction: share("damageReduction"),
            thorns: share("thorns"),
            defense_multiplier: Some(times("defenseMultiplier", 1.0)),
            stun_next_turn: Some(effect.get("stunNextTurn") == Some(&Value::Bool(true))),
            duration_turns: Some(clamped(effect.get("durationTurns"), 1..=10, 1)),
        },
    })
}
