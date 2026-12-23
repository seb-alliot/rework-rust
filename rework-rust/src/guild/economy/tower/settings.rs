//! The settings of the Tower, read again as the bot reads them
//! (`rpgTowerPolicy.ts`): a number out of its limits is brought back within
//! them, and a text or an upgrade that can't be read gives the usual settings.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::Set,
    translation::{t, tf},
};

use super::floors::{OFFERS, after};
use crate::{
    common::sent_values::{clamped, length, text},
    entities::rpg_tower_config::{ActiveModel, Model},
};

const USUAL_NAME: &str = "La Tour";
const USUAL_CURRENCY: &str = "Éclats de Tour";
const LONGEST_NAME: usize = 50;
const LONGEST_DESCRIPTION: usize = 300;
const LONGEST_CURRENCY: usize = 30;
/// How the statistics of the game follow a player into the tower, the usual
/// way first.
const ENTRY_MODES: [&str; 2] = ["COMPRESSED", "RESET"];

/// What each number of the settings is brought back within.
const INHERIT_CAP: RangeInclusive<i32> = 0..=300;
const TITLE_CAP: RangeInclusive<i32> = 0..=200;
const GROWTH: RangeInclusive<i32> = 1..=30;
const BOSS_EVERY: RangeInclusive<i32> = 0..=50;
const BLESSING_EVERY: RangeInclusive<i32> = 0..=20;
const BLESSINGS: RangeInclusive<i32> = 1..=12;
const SHARDS: RangeInclusive<i32> = 0..=1000;
const SHARE: RangeInclusive<i32> = 0..=100;
const WEEKLY_CAP: RangeInclusive<i32> = 0..=1_000_000;
const IDLE_MINUTES: RangeInclusive<i32> = 5..=1440;
const SKILL_PRICE: RangeInclusive<i32> = 0..=1000;

const MOST_UPGRADES: usize = 10;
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

fn usual_upgrades() -> Vec<Value> {
    let upgrade = |id: &str, effect: &str, per_level: i32, most: i32, cost: i32| {
        json!({
            "id": id,
            "enabled": true,
            "name": "",
            "emoji": "",
            "description": "",
            "effect": effect,
            "perLevel": per_level,
            "maxLevel": most,
            "baseCost": cost,
            "costGrowthPercent": 100,
        })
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
fn too_long(name: &str, description: &str) -> Option<String> {
    if length(name) > LONGEST_NAME {
        return Some(tf("api.tower_name_too_long", &[LONGEST_NAME]));
    }
    let is_long = length(description) > LONGEST_DESCRIPTION;
    is_long.then(|| tf("api.tower_description_too_long", &[LONGEST_DESCRIPTION]))
}

fn upgrade(stored: &Value) -> Result<Value, String> {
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
    Ok(json!({
        "id": id,
        "enabled": stored.get("enabled") != Some(&Value::Bool(false)),
        "name": name,
        "emoji": text(stored.get("emoji")),
        "description": description,
        "effect": effect,
        "perLevel": whole("perLevel", limits.clone(), *limits.start()),
        "maxLevel": whole("maxLevel", 1..=20, 1),
        "baseCost": whole("baseCost", 1..=1_000_000, 50),
        "costGrowthPercent": whole("costGrowthPercent", 0..=300, 100),
    }))
}

/// The upgrades, all refused with the first that can't be read.
fn upgrades(stored: Option<&Value>) -> Result<Vec<Value>, String> {
    let Some(stored) = stored.filter(|stored| !stored.is_null()) else {
        return Ok(usual_upgrades());
    };
    let Some(stored) = stored.as_array() else {
        return Err(t("api.tower_upgrades_invalid").into_owned());
    };
    if stored.len() > MOST_UPGRADES {
        return Err(tf("api.tower_too_many_upgrades", &[MOST_UPGRADES]));
    }
    let mut upgrades: Vec<Value> = Vec::with_capacity(stored.len());
    for stored in stored {
        let upgrade = upgrade(stored)?;
        if upgrades.iter().any(|known| known["id"] == upgrade["id"]) {
            return Err(t("api.tower_upgrade_twice").into_owned());
        }
        upgrades.push(upgrade);
    }
    Ok(upgrades)
}

fn merchant(stored: Option<&Value>) -> Value {
    let field = |key: &str| stored.and_then(|stored| stored.get(key));
    let whole = |key: &str, limits, usual| clamped(field(key), limits, usual);
    let sold: Vec<&str> = match field("offers").and_then(Value::as_array) {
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
    json!({
        "offers": sold,
        "potionPrice": whole("potionPrice", 1..=100_000, 20),
        "potionPricePerFloor": whole("potionPricePerFloor", 0..=10_000, 2),
        "healPrice": whole("healPrice", 1..=100_000, 25),
        "healPricePerFloor": whole("healPricePerFloor", 0..=10_000, 3),
        "healPercent": whole("healPercent", 5..=100, 40),
        "gearPrice": whole("gearPrice", 1..=100_000, 40),
        "gearPricePerFloor": whole("gearPricePerFloor", 0..=10_000, 5),
        "potionHealPercent": whole("potionHealPercent", 5..=100, 35),
    })
}

/// A text without the spaces around it, `usual` when there is none.
fn or<'a>(written: &'a str, usual: &'a str) -> &'a str {
    let written = written.trim();
    if written.is_empty() { usual } else { written }
}

fn within(number: i32, limits: RangeInclusive<i32>) -> i32 {
    Ord::clamp(number, *limits.start(), *limits.end())
}

/// A channel to announce in, `None` for what isn't one.
fn channel(written: &str) -> Option<&str> {
    let id = written.trim();
    let is_one = (15..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    is_one.then_some(id)
}

/// The settings of a tower never opened.
fn usual() -> Value {
    json!({
        "enabled": false,
        "name": USUAL_NAME,
        "emoji": "",
        "description": "",
        "entryMode": ENTRY_MODES[0],
        "inheritCapPercent": 50,
        "titleCapPercent": 30,
        "floorGrowthPercent": 8,
        "bossEvery": 10,
        "blessingEvery": 5,
        "maxBlessings": 6,
        "shardsPerFloor": 10,
        "shardsPerRoom": 0,
        "deathShardPercent": 50,
        "leaveShardPercent": 80,
        "weeklyShardCap": 0,
        "idleTimeoutMinutes": 30,
        "currencyName": USUAL_CURRENCY,
        "currencyEmoji": "",
        "upgrades": usual_upgrades(),
        "merchant": merchant(None),
        "floorsAfter": after(""),
        "generatedFog": true,
        "dailyEnabled": false,
        "announceChannelId": null,
        "skillPrice": 10,
    })
}

/// `None` when a text or an upgrade can't be read.
fn normalized(tower: &Model) -> Option<Value> {
    let name = or(&tower.name, USUAL_NAME);
    let description = tower.description.trim();
    let currency = or(&tower.currency_name, USUAL_CURRENCY);
    if length(name) > LONGEST_NAME
        || length(description) > LONGEST_DESCRIPTION
        || length(currency) > LONGEST_CURRENCY
    {
        return None;
    }
    let mode = ENTRY_MODES.iter().find(|mode| **mode == tower.entry_mode);
    let channel_id = tower.announce_channel_id.as_deref().and_then(channel);
    Some(json!({
        "enabled": tower.enabled,
        "name": name,
        "emoji": tower.emoji.trim(),
        "description": description,
        "entryMode": mode.unwrap_or(&ENTRY_MODES[0]),
        "inheritCapPercent": within(tower.inherit_cap_percent, INHERIT_CAP),
        "titleCapPercent": within(tower.title_cap_percent, TITLE_CAP),
        "floorGrowthPercent": within(tower.floor_growth_percent, GROWTH),
        "bossEvery": within(tower.boss_every, BOSS_EVERY),
        "blessingEvery": within(tower.blessing_every, BLESSING_EVERY),
        "maxBlessings": within(tower.max_blessings, BLESSINGS),
        "shardsPerFloor": within(tower.shards_per_floor, SHARDS),
        "shardsPerRoom": within(tower.shards_per_room, SHARDS),
        "deathShardPercent": within(tower.death_shard_percent, SHARE),
        "leaveShardPercent": within(tower.leave_shard_percent, SHARE),
        "weeklyShardCap": within(tower.weekly_shard_cap, WEEKLY_CAP),
        "idleTimeoutMinutes": within(tower.idle_timeout_minutes, IDLE_MINUTES),
        "currencyName": currency,
        "currencyEmoji": tower.currency_emoji.trim(),
        "upgrades": upgrades(tower.upgrades.as_ref()).ok()?,
        "merchant": merchant(tower.merchant.as_ref()),
        "floorsAfter": after(&tower.floors_after),
        "generatedFog": tower.generated_fog,
        "dailyEnabled": tower.daily_enabled,
        "announceChannelId": channel_id,
        "skillPrice": within(tower.skill_price, SKILL_PRICE),
    }))
}

/// The settings of the tower, the usual ones for a server that has none.
pub(super) fn of_tower(tower: Option<&Model>) -> Value {
    let Some(tower) = tower else {
        return usual();
    };
    let mut settings = normalized(tower).unwrap_or_else(usual);
    settings["enabled"] = json!(tower.enabled);
    settings
}

/// The settings the page sends, all of them at once: one it leaves out goes
/// back to the usual. The error is for whoever wrote them.
pub(super) fn columns(sent: &Value) -> Result<ActiveModel, String> {
    let field = |key: &str| sent.get(key);
    let words = |key: &str| text(field(key)).to_string();
    let whole = |key: &str, limits, usual| Set(clamped(field(key), limits, usual));
    let is_on = |key: &str| field(key) == Some(&Value::Bool(true));

    let name = or(text(field("name")), USUAL_NAME);
    let description = text(field("description"));
    if let Some(why) = too_long(name, description) {
        return Err(why);
    }
    let currency = or(text(field("currencyName")), USUAL_CURRENCY);
    if length(currency) > LONGEST_CURRENCY {
        return Err(tf("api.tower_currency_too_long", &[LONGEST_CURRENCY]));
    }
    let mode = field("entryMode").and_then(Value::as_str);
    let mode = ENTRY_MODES.into_iter().find(|known| Some(*known) == mode);
    let after_last = field("floorsAfter").and_then(Value::as_str);
    let channel_id = channel(text(field("announceChannelId")));
    Ok(ActiveModel {
        enabled: Set(is_on("enabled")),
        name: Set(name.to_string()),
        emoji: Set(words("emoji")),
        description: Set(description.to_string()),
        entry_mode: Set(mode.unwrap_or(ENTRY_MODES[0]).to_string()),
        inherit_cap_percent: whole("inheritCapPercent", INHERIT_CAP, 50),
        title_cap_percent: whole("titleCapPercent", TITLE_CAP, 30),
        floor_growth_percent: whole("floorGrowthPercent", GROWTH, 8),
        boss_every: whole("bossEvery", BOSS_EVERY, 10),
        blessing_every: whole("blessingEvery", BLESSING_EVERY, 5),
        max_blessings: whole("maxBlessings", BLESSINGS, 6),
        shards_per_floor: whole("shardsPerFloor", SHARDS, 10),
        shards_per_room: whole("shardsPerRoom", SHARDS, 0),
        death_shard_percent: whole("deathShardPercent", SHARE, 50),
        leave_shard_percent: whole("leaveShardPercent", SHARE, 80),
        weekly_shard_cap: whole("weeklyShardCap", WEEKLY_CAP, 0),
        idle_timeout_minutes: whole("idleTimeoutMinutes", IDLE_MINUTES, 30),
        skill_price: whole("skillPrice", SKILL_PRICE, 10),
        currency_name: Set(currency.to_string()),
        currency_emoji: Set(words("currencyEmoji")),
        upgrades: Set(Some(json!(upgrades(field("upgrades"))?))),
        merchant: Set(Some(merchant(field("merchant")))),
        floors_after: Set(after(after_last.unwrap_or_default()).to_string()),
        generated_fog: Set(field("generatedFog") != Some(&Value::Bool(false))),
        daily_enabled: Set(is_on("dailyEnabled")),
        announce_channel_id: Set(channel_id.map(str::to_string)),
        ..Default::default()
    })
}
