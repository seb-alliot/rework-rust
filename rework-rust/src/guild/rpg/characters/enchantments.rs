//! The enchantments put on the gear (`rpgEnchantments.ts`): what each tier of
//! them gives. Their names and texts are in the item form of `guild_economy`.
use runique::prelude::serde_json::Value;

use super::bonuses::Bonuses;
use crate::chance::js_numbers::floor_i32;

const MOST_TIER: i32 = 3;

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

/// Adds the enchantments written on a piece: `[{ id, tier }]`. What can't be
/// read is left out, and an enchantment counts once.
pub(super) fn add_written(total: &mut Bonuses, written: &Value) {
    let mut seen: Vec<&str> = Vec::new();
    for one in written.as_array().into_iter().flatten() {
        let Some(id) = one.get("id").and_then(Value::as_str) else {
            continue;
        };
        let tier = one.get("tier").and_then(Value::as_f64).map_or(0, floor_i32);
        if tier < 1 || seen.contains(&id) {
            continue;
        }
        if let Some(bonuses) = first_tier(id) {
            seen.push(id);
            total.add(&bonuses, f64::from(Ord::min(tier, MOST_TIER)));
        }
    }
}
