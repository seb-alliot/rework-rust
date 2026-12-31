//! The enchantments put on the gear (`rpgEnchantments.ts`): what each tier of
//! them gives. Their names and texts are in the item form of `guild_economy`.
use runique::prelude::serde_json::{Value, json};

use super::bonuses::Bonuses;
use crate::chance::js_numbers::floor_i32;

pub const MOST_TIER: i32 = 3;

/// What an enchantment gives at its first tier, `None` for an unknown one.
fn first_tier(id: &str) -> Option<Bonuses> {
    let mut bonuses = Bonuses::NONE;
    match id {
        "flame" => bonuses.attack_share = 0.06,
        "keen" => bonuses.critical_chance = 0.04,
        "sunder" => bonuses.armor_piercing = 0.07,
        "vampiric" => bonuses.lifesteal = 0.05,
        "bulwark" => bonuses.defense_share = 0.06,
        "vitality" => bonuses.max_health_share = 0.05,
        "thorns" => bonuses.thorns = 0.08,
        "warding" => bonuses.damage_reduction = 0.03,
        "swiftness" => bonuses.speed_share = 0.04,
        _ => return None,
    }
    Some(bonuses)
}

/// The enchantments written on a piece: `[{ id, tier }]`. What can't be read is left out,
/// and an enchantment counts once.
fn known(written: &Value) -> Vec<(&str, i32, Bonuses)> {
    let mut found: Vec<(&str, i32, Bonuses)> = Vec::new();
    for one in written.as_array().into_iter().flatten() {
        let Some(id) = one.get("id").and_then(Value::as_str) else {
            continue;
        };
        let tier = one.get("tier").and_then(Value::as_f64).map_or(0, floor_i32);
        if tier < 1 || found.iter().any(|(seen, ..)| *seen == id) {
            continue;
        }
        if let Some(bonuses) = first_tier(id) {
            found.push((id, Ord::min(tier, MOST_TIER), bonuses));
        }
    }
    found
}

/// Adds the enchantments written on a piece.
pub(super) fn add_written(total: &mut Bonuses, written: &Value) {
    for (_, tier, bonuses) in known(written) {
        total.add(&bonuses, f64::from(tier));
    }
}

/// The enchantments written on a piece, without what the game doesn't know.
pub fn cleaned(written: &Value) -> Vec<Value> {
    known(written)
        .into_iter()
        .map(|(id, tier, _)| json!({ "id": id, "tier": tier }))
        .collect()
}
