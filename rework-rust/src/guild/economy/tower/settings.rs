//! The settings of the Tower, read again as the bot reads them
//! (`rpgTowerPolicy.ts`): a number out of its limits is brought back within
//! them, and a text or an upgrade that can't be read gives the usual settings.
use std::ops::RangeInclusive;

use runique::prelude::Serialize;

use crate::formulaires::towers::tower_settings::*;
use base_writing::sent_values::length;
use entities_games::rpg_tower_config::Model;

pub(super) fn number_within(number: i32, limits: RangeInclusive<i32>) -> i32 {
    Ord::clamp(number, *limits.start(), *limits.end())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TowerRules<'a> {
    pub enabled: bool,
    pub name: &'a str,
    pub emoji: &'a str,
    pub description: &'a str,
    pub entry_mode: &'static str,
    pub inherit_cap_percent: i32,
    pub title_cap_percent: i32,
    pub floor_growth_percent: i32,
    pub boss_every: i32,
    pub blessing_every: i32,
    pub max_blessings: i32,
    pub shards_per_floor: i32,
    pub shards_per_room: i32,
    pub death_shard_percent: i32,
    pub leave_shard_percent: i32,
    pub weekly_shard_cap: i32,
    pub idle_timeout_minutes: i32,
    pub currency_name: &'a str,
    pub currency_emoji: &'a str,
    pub upgrades: Vec<Upgrade>,
    pub merchant: Merchant,
    pub floors_after: &'static str,
    pub generated_fog: bool,
    pub daily_enabled: bool,
    pub announce_channel_id: Option<&'a str>,
    pub skill_price: i32,
}

/// The settings of a tower never opened.
fn usual_settings<'a>() -> TowerRules<'a> {
    TowerRules {
        enabled: false,
        name: USUAL_NAME,
        emoji: "",
        description: "",
        entry_mode: ENTRY_MODES[0],
        inherit_cap_percent: 50,
        title_cap_percent: 30,
        floor_growth_percent: 8,
        boss_every: 10,
        blessing_every: 5,
        max_blessings: 6,
        shards_per_floor: 10,
        shards_per_room: 0,
        death_shard_percent: 50,
        leave_shard_percent: 80,
        weekly_shard_cap: 0,
        idle_timeout_minutes: 30,
        currency_name: USUAL_CURRENCY,
        currency_emoji: "",
        upgrades: usual_upgrades(),
        merchant: merchant(None),
        floors_after: behavior_after_last_floor(""),
        generated_fog: true,
        daily_enabled: false,
        announce_channel_id: None,
        skill_price: 10,
    }
}

/// `None` when a text or an upgrade can't be read.
fn normalized(tower: &Model) -> Option<TowerRules<'_>> {
    let name = text_or_usual(&tower.name, USUAL_NAME);
    let description = tower.description.trim();
    let currency = text_or_usual(&tower.currency_name, USUAL_CURRENCY);
    if length(name) > LONGEST_NAME
        || length(description) > LONGEST_DESCRIPTION
        || length(currency) > LONGEST_CURRENCY
    {
        return None;
    }
    let mut modes = ENTRY_MODES.into_iter();
    let mode = modes.find(|mode| *mode == tower.entry_mode);
    Some(TowerRules {
        enabled: tower.enabled,
        name,
        emoji: tower.emoji.trim(),
        description,
        entry_mode: mode.unwrap_or(ENTRY_MODES[0]),
        inherit_cap_percent: number_within(tower.inherit_cap_percent, INHERIT_CAP),
        title_cap_percent: number_within(tower.title_cap_percent, TITLE_CAP),
        floor_growth_percent: number_within(tower.floor_growth_percent, GROWTH),
        boss_every: number_within(tower.boss_every, BOSS_EVERY),
        blessing_every: number_within(tower.blessing_every, BLESSING_EVERY),
        max_blessings: number_within(tower.max_blessings, BLESSINGS),
        shards_per_floor: number_within(tower.shards_per_floor, SHARDS),
        shards_per_room: number_within(tower.shards_per_room, SHARDS),
        death_shard_percent: number_within(tower.death_shard_percent, SHARE),
        leave_shard_percent: number_within(tower.leave_shard_percent, SHARE),
        weekly_shard_cap: number_within(tower.weekly_shard_cap, WEEKLY_CAP),
        idle_timeout_minutes: number_within(tower.idle_timeout_minutes, IDLE_MINUTES),
        currency_name: currency,
        currency_emoji: tower.currency_emoji.trim(),
        upgrades: upgrades(tower.upgrades.as_ref()).ok()?,
        merchant: merchant(tower.merchant.as_ref()),
        floors_after: behavior_after_last_floor(&tower.floors_after),
        generated_fog: tower.generated_fog,
        daily_enabled: tower.daily_enabled,
        announce_channel_id: tower.announce_channel_id.as_deref().and_then(channel),
        skill_price: number_within(tower.skill_price, SKILL_PRICE),
    })
}

/// The settings of the tower, the usual ones for a server that has none.
pub(super) fn of_tower(tower: Option<&Model>) -> TowerRules<'_> {
    let Some(tower) = tower else {
        return usual_settings();
    };
    TowerRules {
        enabled: tower.enabled,
        ..normalized(tower).unwrap_or_else(usual_settings)
    }
}
