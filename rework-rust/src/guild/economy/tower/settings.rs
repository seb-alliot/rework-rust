//! The settings of the Tower, read again as the bot reads them
//! (`rpgTowerPolicy.ts`): a number out of its limits is brought back within
//! them, and a text or an upgrade that can't be read gives the usual settings.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};

use crate::formulaires::towers::tower_settings::*;
use base::common::web::sent_values::length;
use entities_games::rpg_tower_config::Model;

fn number_within(number: i32, limits: RangeInclusive<i32>) -> i32 {
    Ord::clamp(number, *limits.start(), *limits.end())
}

/// The settings of a tower never opened.
fn usual_settings() -> Value {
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
        "floorsAfter": behavior_after_last_floor(""),
        "generatedFog": true,
        "dailyEnabled": false,
        "announceChannelId": null,
        "skillPrice": 10,
    })
}

/// `None` when a text or an upgrade can't be read.
fn normalized(tower: &Model) -> Option<Value> {
    let name = text_or_usual(&tower.name, USUAL_NAME);
    let description = tower.description.trim();
    let currency = text_or_usual(&tower.currency_name, USUAL_CURRENCY);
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
        "inheritCapPercent": number_within(tower.inherit_cap_percent, INHERIT_CAP),
        "titleCapPercent": number_within(tower.title_cap_percent, TITLE_CAP),
        "floorGrowthPercent": number_within(tower.floor_growth_percent, GROWTH),
        "bossEvery": number_within(tower.boss_every, BOSS_EVERY),
        "blessingEvery": number_within(tower.blessing_every, BLESSING_EVERY),
        "maxBlessings": number_within(tower.max_blessings, BLESSINGS),
        "shardsPerFloor": number_within(tower.shards_per_floor, SHARDS),
        "shardsPerRoom": number_within(tower.shards_per_room, SHARDS),
        "deathShardPercent": number_within(tower.death_shard_percent, SHARE),
        "leaveShardPercent": number_within(tower.leave_shard_percent, SHARE),
        "weeklyShardCap": number_within(tower.weekly_shard_cap, WEEKLY_CAP),
        "idleTimeoutMinutes": number_within(tower.idle_timeout_minutes, IDLE_MINUTES),
        "currencyName": currency,
        "currencyEmoji": tower.currency_emoji.trim(),
        "upgrades": upgrades(tower.upgrades.as_ref()).ok()?,
        "merchant": merchant(tower.merchant.as_ref()),
        "floorsAfter": behavior_after_last_floor(&tower.floors_after),
        "generatedFog": tower.generated_fog,
        "dailyEnabled": tower.daily_enabled,
        "announceChannelId": channel_id,
        "skillPrice": number_within(tower.skill_price, SKILL_PRICE),
    }))
}

/// The settings of the tower, the usual ones for a server that has none.
pub(super) fn of_tower(tower: Option<&Model>) -> Value {
    let Some(tower) = tower else {
        return usual_settings();
    };
    let mut settings = normalized(tower).unwrap_or_else(usual_settings);
    settings["enabled"] = json!(tower.enabled);
    settings
}
