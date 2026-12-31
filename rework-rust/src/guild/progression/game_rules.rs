//! The rules of the game a server sets: the arena, the prices of the services, the
//! progression, the daily rewards, the dungeons, the raids, the fishing, the campaign and
//! the village of the guilds. The limits are those the bot plays with (`rpgRules.ts`).
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    sea_orm::Value as Stored,
};

use base_writing::sent_values::clamped;
use entities_games::economy_config::{ActiveModel, Column, Model};

pub struct Rule {
    pub name: &'static str,
    pub least: i32,
    pub most: i32,
    /// What it was before servers could set it.
    pub usual: i32,
    column: Column,
}

/// How many dungeons a server may have.
pub const MOST_DUNGEONS: &str = "dungeonsPerGuildMax";

/// After how many idle minutes a game in a dungeon is lost.
pub const DUNGEON_PATIENCE: &str = "dungeonIdleTimeoutMin";

/// What closes a part of the game.
pub const SWITCHES: [&str; 3] = ["arenaEnabled", "campaignEnabled", "villageEnabled"];

const fn rule(name: &'static str, column: Column, limits: (i32, i32), usual: i32) -> Rule {
    Rule {
        name,
        least: limits.0,
        most: limits.1,
        usual,
        column,
    }
}

/// Their limits, then their usual value.
#[rustfmt::skip]
pub const RULES: [Rule; 28] = [
    rule("arenaMinLevel", Column::ArenaMinLevel, (1, 1_000), 5),
    rule("arenaEnergyCost", Column::ArenaEnergyCost, (0, 1_000), 20),
    rule("arenaCooldownMin", Column::ArenaCooldownMin, (0, 1_440), 5),
    rule("reclassCost", Column::ReclassCost, (0, 1_000_000), 2_500),
    rule("respecCost", Column::RespecCost, (0, 1_000_000), 1_500),
    rule("disenchantCost", Column::DisenchantCost, (0, 1_000_000), 750),
    rule("classUnlockLevel", Column::ClassUnlockLevel, (1, 1_000), 5),
    rule("statPointsPerLevel", Column::StatPointsPerLevel, (0, 20), 3),
    rule("dailyStreakEarlyStepPct", Column::DailyStreakEarlyStepPct, (0, 100), 10),
    rule("dailyStreakEarlyDays", Column::DailyStreakEarlyDays, (0, 365), 5),
    rule("dailyStreakLateStepPct", Column::DailyStreakLateStepPct, (0, 100), 1),
    rule("dailyStreakMaxBonusPct", Column::DailyStreakMaxBonusPct, (0, 1_000), 100),
    rule("firstWinBonusPct", Column::FirstWinBonusPct, (0, 1_000), 50),
    rule("dungeonIdleTimeoutMin", Column::DungeonIdleTimeoutMin, (5, 1_440), 60),
    rule("dungeonsPerGuildMax", Column::DungeonsPerGuildMax, (1, 20), 20),
    rule("raidEqualSharePct", Column::RaidEqualSharePct, (0, 100), 30),
    rule("fishWeightCommon", Column::FishWeightCommon, (0, 1_000), 60),
    rule("fishWeightUncommon", Column::FishWeightUncommon, (0, 1_000), 25),
    rule("fishWeightRare", Column::FishWeightRare, (0, 1_000), 10),
    rule("fishWeightEpic", Column::FishWeightEpic, (0, 1_000), 4),
    rule("fishWeightLegendary", Column::FishWeightLegendary, (0, 1_000), 1),
    rule("campaignRewardPct", Column::CampaignRewardPct, (0, 1_000), 100),
    rule("campaignTargetPct", Column::CampaignTargetPct, (10, 1_000), 100),
    rule("guildBuildingCostPct", Column::GuildBuildingCostPct, (10, 1_000), 100),
    rule("guildShopDiscountCapPct", Column::GuildShopDiscountCapPct, (0, 75), 30),
    rule("guildForgeSuccessCapPct", Column::GuildForgeSuccessCapPct, (0, 50), 15),
    rule("guildXpBonusCapPct", Column::GuildXpBonusCapPct, (0, 200), 50),
    rule("guildCoinBonusCapPct", Column::GuildCoinBonusCapPct, (0, 200), 50),
];

pub fn find(name: &str) -> Option<&'static Rule> {
    RULES.iter().find(|rule| rule.name == name)
}

/// The rule `name` as the game plays it: a number out of its limits is brought
/// back within them. An unknown name gives 0.
pub fn in_place(settings: &Model, name: &str) -> i32 {
    let Some(rule) = find(name) else {
        return 0;
    };
    match settings.get(rule.column) {
        Stored::Int(Some(number)) => Ord::clamp(number, rule.least, rule.most),
        _ => rule.usual,
    }
}

/// The rules in place, by name.
pub fn shown(settings: &Model) -> Map<String, Value> {
    let switches = [
        settings.arena_enabled,
        settings.campaign_enabled,
        settings.village_enabled,
    ];
    let numbers = RULES
        .iter()
        .filter_map(|rule| match settings.get(rule.column) {
            Stored::Int(Some(number)) => Some((rule.name.to_string(), json!(number))),
            _ => None,
        });
    SWITCHES
        .iter()
        .zip(switches)
        .map(|(name, is_on)| ((*name).to_string(), json!(is_on)))
        .chain(numbers)
        .collect()
}

/// Writes the numbers of `sent` in `row`, each brought back within its limits. One that was
/// emptied stays as it is: a price that was erased doesn't become free.
pub fn write_numbers(row: &mut ActiveModel, sent: &Value) {
    for rule in &RULES {
        let value = sent.get(rule.name).filter(|value| value.is_number());
        if value.is_some() {
            let number = clamped(value, rule.least..=rule.most, rule.usual);
            row.set(rule.column, number.into());
        }
    }
}
