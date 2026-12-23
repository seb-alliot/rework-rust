//! A monster as the dashboard or a file sends it, brought back within what
//! the game plays with.
// Bot: rpgBestiaryPolicy.ts, `normalizeMonsterInput`.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
};

use crate::{
    common::{
        format::is_discord_id,
        sent_values::{clamped, cut, length, text},
    },
    entities::rpg_monster::ActiveModel,
};

const LONGEST_NAME: usize = 60;
const LONGEST_DESCRIPTION: usize = 400;
const MOST_DROPS: usize = 8;
const USUAL_EMOJI: &str = "👹";

/// As far as the players climb: nothing stops them.
const LEVEL: RangeInclusive<i32> = 1..=1_000_000;
const HEALTH: RangeInclusive<i32> = 1..=1_000_000_000;
const STATISTIC: RangeInclusive<i32> = 0..=1_000_000;
const REWARD: RangeInclusive<i32> = 0..=1_000_000;
const RESPAWN_HOURS: RangeInclusive<i32> = 1..=720;
const CLAN_POINTS: RangeInclusive<i32> = 0..=100_000;

/// What names something else is apart: it has to be checked, and a file may
/// name what this server doesn't have.
pub(super) struct MonsterForm {
    pub name: String,
    pub drops: Vec<Value>,
    pub first_item: Option<String>,
    pub first_role: Option<String>,
    pub first_title: Option<String>,
    pub win_title: Option<String>,
    others: ActiveModel,
}

fn filled(value: Option<&Value>) -> Option<String> {
    let value = text(value);
    (!value.is_empty()).then(|| value.to_string())
}

/// The drops sent, each item once; the error says what is wrong.
fn drops(sent: Option<&Value>) -> Result<Vec<Value>, String> {
    let Some(sent) = sent else {
        return Ok(Vec::new());
    };
    let sent = sent
        .as_array()
        .ok_or_else(|| t("api.monster_drops_invalid"))?;
    if sent.len() > MOST_DROPS {
        return Err(tf("api.monster_too_many_drops", &[MOST_DROPS]));
    }
    let mut names: Vec<&str> = Vec::with_capacity(sent.len());
    for drop in sent {
        let name = text(drop.get("itemName"));
        if name.is_empty() {
            return Err(t("api.monster_drop_unnamed").into_owned());
        }
        if names.contains(&name) {
            return Err(tf("api.monster_drop_twice", &[name]));
        }
        names.push(name);
    }
    let read = super::bestiary_export::drops(&json!(sent));
    // Only a drop without a chance is left out now that all have a name.
    let lacking = names
        .into_iter()
        .find(|name| !read.iter().any(|drop| drop["itemName"] == *name));
    match lacking {
        Some(name) => Err(tf("api.monster_drop_chance", &[name])),
        None => Ok(read),
    }
}

impl MonsterForm {
    /// Reads `sent`; the error says what is wrong.
    pub(super) fn read(sent: &Value) -> Result<Self, String> {
        let field = |name: &str| sent.get(name);
        let name = text(field("name"));
        if name.is_empty() {
            return Err(t("api.monster_name_missing").into_owned());
        }
        if length(name) > LONGEST_NAME {
            return Err(tf("api.monster_name_too_long", &[LONGEST_NAME]));
        }
        let description = cut(text(field("description")), LONGEST_DESCRIPTION);
        if description.is_empty() {
            return Err(t("api.monster_description_missing").into_owned());
        }
        let drops = drops(field("drops"))?;
        let is_boss = field("isBoss") == Some(&Value::Bool(true));
        // Without a wait, a boss would be fought over and over.
        let respawn = is_boss.then(|| clamped(field("bossRespawnHours"), RESPAWN_HOURS, 1));
        let number = |name, limits, usual| Set(clamped(field(name), limits, usual));
        Ok(Self {
            name: name.to_string(),
            drops,
            first_item: filled(field("firstKillItemName")),
            first_role: filled(field("firstKillRoleId")).filter(|id| is_discord_id(id)),
            first_title: filled(field("firstKillTitleId")),
            win_title: filled(field("winTitleId")),
            others: ActiveModel {
                description: Set(description.to_string()),
                emoji: Set(filled(field("emoji")).unwrap_or_else(|| USUAL_EMOJI.to_string())),
                level: number("level", LEVEL, 1),
                health: number("health", HEALTH, 50),
                attack: number("attack", STATISTIC, 8),
                defense: number("defense", STATISTIC, 5),
                speed: number("speed", STATISTIC, 5),
                xp_reward: number("xpReward", REWARD, 20),
                coin_reward: number("coinReward", REWARD, 10),
                is_boss: Set(is_boss),
                boss_respawn_hours: Set(respawn),
                clan_points: number("clanPoints", CLAN_POINTS, 0),
                first_kill_coin_reward: number("firstKillCoinReward", REWARD, 0),
                first_kill_xp_reward: number("firstKillXpReward", REWARD, 0),
                first_kill_clan_points: number("firstKillClanPoints", CLAN_POINTS, 0),
                enabled: Set(field("enabled") != Some(&Value::Bool(false))),
                ..Default::default()
            },
        })
    }

    /// The items it names.
    pub(super) fn items(&self) -> Vec<&str> {
        let dropped = self
            .drops
            .iter()
            .filter_map(|drop| drop["itemName"].as_str());
        dropped.chain(self.first_item.as_deref()).collect()
    }

    /// The columns to write, for the server `data_id`.
    pub(super) fn into_columns(self, data_id: &str) -> ActiveModel {
        ActiveModel {
            guild_id: Set(Some(data_id.to_string())),
            name: Set(self.name),
            drops: Set(Value::Array(self.drops)),
            first_kill_item_name: Set(self.first_item),
            first_kill_role_id: Set(self.first_role),
            first_kill_title_id: Set(self.first_title),
            win_title_id: Set(self.win_title),
            ..self.others
        }
    }
}
