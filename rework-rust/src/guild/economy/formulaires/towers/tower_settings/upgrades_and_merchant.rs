//! The upgrades of a tower, and what its merchant sells.
use std::ops::RangeInclusive;

use runique::{
    prelude::{Serialize, serde_json::Value, *},
    translation::{t, tf},
};

use super::{LONGEST_DESCRIPTION, LONGEST_NAME, OFFERS};
use base_writing::sent_values::{clamped, length, text};

pub const MOST_UPGRADES: usize = 10;

const LONGEST_UPGRADE_ID: usize = 24;

/// What an upgrade improves, and within which limits at each level.
const EFFECTS: [(&str, RangeInclusive<i32>); 8] = [
    ("POTION", 1..=5),
    ("HEALTH", 1..=100),
    ("ATTACK", 1..=100),
    ("DEFENSE", 1..=100),
    ("SPEED", 1..=100),
    ("CRIT", 1..=20),
    ("GOLD", 1..=10_000),
    ("FORTUNE", 1..=10),
];

/// What the players buy with their shards, level by level.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Upgrade {
    pub id: String,
    pub enabled: bool,
    pub name: String,
    pub emoji: String,
    pub description: String,
    pub effect: &'static str,
    pub per_level: i32,
    pub max_level: i32,
    pub base_cost: i32,
    pub cost_growth_percent: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Merchant {
    pub offers: Vec<&'static str>,
    pub potion_price: i32,
    pub potion_price_per_floor: i32,
    pub heal_price: i32,
    pub heal_price_per_floor: i32,
    pub heal_percent: i32,
    pub gear_price: i32,
    pub gear_price_per_floor: i32,
    pub potion_heal_percent: i32,
}

pub fn usual_upgrades() -> Vec<Upgrade> {
    let upgrade = |id: &str, effect, per_level, max_level, base_cost| Upgrade {
        id: id.to_string(),
        enabled: true,
        name: String::new(),
        emoji: String::new(),
        description: String::new(),
        effect,
        per_level,
        max_level,
        base_cost,
        cost_growth_percent: 100,
    };
    vec![
        upgrade("potion", "POTION", 1, 3, 25),
        upgrade("vigor", "HEALTH", 5, 5, 40),
    ]
}

fn is_upgrade_id(id: &str) -> bool {
    (1..=LONGEST_UPGRADE_ID).contains(&id.len())
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

/// The first text that is too long, as told to whoever wrote it.
pub(super) fn too_long(name: &str, description: &str) -> Option<String> {
    if length(name) > LONGEST_NAME {
        return Some(tf("api.tower_name_too_long", &[LONGEST_NAME]));
    }
    let is_long = length(description) > LONGEST_DESCRIPTION;
    is_long.then(|| tf("api.tower_description_too_long", &[LONGEST_DESCRIPTION]))
}

fn upgrade(stored: &Value) -> Result<Upgrade, String> {
    if !stored.is_object() {
        return Err(t("api.tower_upgrade_invalid").into_owned());
    }
    let id = text(stored.get("id")).to_lowercase();
    if !is_upgrade_id(&id) {
        return Err(t("api.tower_upgrade_id_invalid").into_owned());
    }
    let effect = stored.get("effect").and_then(Value::as_str);
    let known = EFFECTS.iter().find(|(known, _)| Some(*known) == effect);
    let Some((effect, limits)) = known else {
        return Err(t("api.tower_upgrade_effect_unknown").into_owned());
    };
    let name = text(stored.get("name"));
    let description = text(stored.get("description"));
    if let Some(why) = too_long(name, description) {
        return Err(why);
    }
    let whole = |key: &str, limits, usual| clamped(stored.get(key), limits, usual);
    Ok(Upgrade {
        id,
        enabled: stored.get("enabled") != Some(&Value::Bool(false)),
        name: name.to_string(),
        emoji: text(stored.get("emoji")).to_string(),
        description: description.to_string(),
        effect,
        per_level: whole("perLevel", limits.clone(), *limits.start()),
        max_level: whole("maxLevel", 1..=20, 1),
        base_cost: whole("baseCost", 1..=1_000_000, 50),
        cost_growth_percent: whole("costGrowthPercent", 0..=300, 100),
    })
}

/// The upgrades, all refused with the first that can't be read.
pub fn upgrades(stored: Option<&Value>) -> Result<Vec<Upgrade>, String> {
    let Some(stored) = stored.filter(|stored| !stored.is_null()) else {
        return Ok(usual_upgrades());
    };
    let Some(stored) = stored.as_array() else {
        return Err(t("api.tower_upgrades_invalid").into_owned());
    };
    if stored.len() > MOST_UPGRADES {
        return Err(tf("api.tower_too_many_upgrades", &[MOST_UPGRADES]));
    }
    let mut upgrades: Vec<Upgrade> = Vec::with_capacity(stored.len());
    for stored in stored {
        let upgrade = upgrade(stored)?;
        if upgrades.iter().any(|known| known.id == upgrade.id) {
            return Err(t("api.tower_upgrade_twice").into_owned());
        }
        upgrades.push(upgrade);
    }
    Ok(upgrades)
}

pub fn merchant(stored: Option<&Value>) -> Merchant {
    let field = |key: &str| stored.and_then(|stored| stored.get(key));
    let whole = |key: &str, limits, usual| clamped(field(key), limits, usual);
    let sold: Vec<&'static str> = match field("offers").and_then(Value::as_array) {
        Some(sent) => {
            let is_sold = |offer: &&str| sent.iter().any(|sent| sent.as_str() == Some(*offer));
            OFFERS.into_iter().filter(is_sold).collect()
        }
        None => Vec::new(),
    };
    // A merchant with nothing to sell would only be a wasted room.
    let sold = if sold.is_empty() {
        OFFERS.to_vec()
    } else {
        sold
    };
    Merchant {
        offers: sold,
        potion_price: whole("potionPrice", 1..=100_000, 20),
        potion_price_per_floor: whole("potionPricePerFloor", 0..=10_000, 2),
        heal_price: whole("healPrice", 1..=100_000, 25),
        heal_price_per_floor: whole("healPricePerFloor", 0..=10_000, 3),
        heal_percent: whole("healPercent", 5..=100, 40),
        gear_price: whole("gearPrice", 1..=100_000, 40),
        gear_price_per_floor: whole("gearPricePerFloor", 0..=10_000, 5),
        potion_heal_percent: whole("potionHealPercent", 5..=100, 35),
    }
}
