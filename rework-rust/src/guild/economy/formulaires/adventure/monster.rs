//! A creature of the bestiary: `/rpg/monsters/save`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/monsters`
//! (`guild::economy::monster_changes::save_monster`). A file of the bestiary holds the same
//! creatures.
// Bot: rpgBestiaryPolicy.ts, `normalizeMonsterInput`.
use std::ops::RangeInclusive;

use runique::{
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
    translation::{t, tf},
};

use crate::formulaires::general::role_playing::KEPT;
use base_writing::{
    format::is_discord_id,
    sent_values::{clamped, cut_text, length, number, text},
};
use entities_games::rpg_monster::{self, ActiveModel};
use form_shared::page_form::{
    Field, List, PageForm,
    Sent::{Json, Number, Percent, Toggle, Words, WordsOrNull},
    describe,
};

/// The list of lines of the form.
pub const LOOT: &str = "drops";
pub const MOST_LOOT: usize = 8;
const USUAL_LOOT_EMOJI: &str = "📦";
const MOST_COINS: f64 = 1_000_000.0;
const LONGEST_NAME: usize = 60;
const LONGEST_DESCRIPTION: usize = 400;
const USUAL_EMOJI: &str = "👹";

/// As far as the players climb: nothing stops them.
const LEVEL: RangeInclusive<i32> = 1..=1_000_000;
const HEALTH: RangeInclusive<i32> = 1..=1_000_000_000;
const STATISTIC: RangeInclusive<i32> = 0..=1_000_000;
const REWARD: RangeInclusive<i32> = 0..=1_000_000;
const RESPAWN_HOURS: RangeInclusive<i32> = 1..=720;
const CLAN_POINTS: RangeInclusive<i32> = 0..=100_000;

#[form(
    schema = rpg_monster,
    fields = [
        name, description, emoji, level, health, attack, defense, speed, xp_reward, coin_reward,
        is_boss, boss_respawn_hours, clan_points, win_title_id, first_kill_coin_reward,
        first_kill_xp_reward, first_kill_clan_points, first_kill_item_name, first_kill_role_id,
        first_kill_title_id, enabled
    ]
)]
pub struct Monster;

impl PageForm for Monster {
    const NAME: &'static str = "creature_details";
    const FIELDS: &'static [Field] = &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("level", Number),
        ("health", Number),
        ("attack", Number),
        ("defense", Number),
        ("speed", Number),
        ("xpReward", Number),
        ("coinReward", Number),
        ("isBoss", Toggle),
        ("bossRespawnHours", Number),
        ("clanPoints", Number),
        ("winTitleId", WordsOrNull),
        ("enabled", Toggle),
        ("firstKillCoinReward", Number),
        ("firstKillXpReward", Number),
        ("firstKillClanPoints", Number),
        ("firstKillItemName", WordsOrNull),
        ("firstKillRoleId", WordsOrNull),
        ("firstKillTitleId", WordsOrNull),
    ];
    const LISTS: &'static [List] = &[List {
        name: LOOT,
        most: MOST_LOOT,
        fields: &[
            ("emoji", Words),
            ("itemName", Words),
            ("chance", Percent),
            ("coinBonus", Number),
        ],
        lists: &[],
    }];
}

impl RuniqueForm for Monster {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

/// What names something else is apart: it has to be checked, and a file may
/// name what this server doesn't have.
pub struct SentMonster {
    pub name: String,
    pub drops: Vec<DroppedItem>,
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

/// What a beaten monster may leave.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedItem {
    pub item_name: String,
    pub emoji: String,
    pub chance: f64,
    pub coin_bonus: i64,
}

/// The drops sent, each item once; the error says what is wrong.
fn drops(sent: Option<&Value>) -> Result<Vec<DroppedItem>, String> {
    let Some(sent) = sent else {
        return Ok(Vec::new());
    };
    let sent = sent
        .as_array()
        .ok_or_else(|| t("api.monster_drops_invalid"))?;
    if sent.len() > MOST_LOOT {
        return Err(tf("api.monster_too_many_drops", &[MOST_LOOT]));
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
    let read = readable(sent);
    // Only a drop without a chance is left out now that all have a name.
    let lacking = names
        .into_iter()
        .find(|name| !read.iter().any(|drop| drop.item_name == *name));
    match lacking {
        Some(name) => Err(tf("api.monster_drop_chance", &[name])),
        None => Ok(read),
    }
}

impl Monster {
    /// Reads `sent`; the error says what is wrong.
    pub fn read(sent: &Value) -> Result<SentMonster, String> {
        let field = |name: &str| sent.get(name);
        let name = text(field("name"));
        if name.is_empty() {
            return Err(t("api.monster_name_missing").into_owned());
        }
        if length(name) > LONGEST_NAME {
            return Err(tf("api.monster_name_too_long", &[LONGEST_NAME]));
        }
        let description = cut_text(text(field("description")), LONGEST_DESCRIPTION);
        if description.is_empty() {
            return Err(t("api.monster_description_missing").into_owned());
        }
        let drops = drops(field(LOOT))?;
        let is_boss = field("isBoss") == Some(&Value::Bool(true));
        // Without a wait, a boss would be fought over and over.
        let respawn = is_boss.then(|| clamped(field("bossRespawnHours"), RESPAWN_HOURS, 1));
        let number = |name, limits, usual| Set(clamped(field(name), limits, usual));
        Ok(SentMonster {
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
}

impl SentMonster {
    /// The items it names.
    pub fn items(&self) -> Vec<&str> {
        let dropped = self.drops.iter().map(|drop| drop.item_name.as_str());
        dropped.chain(self.first_item.as_deref()).collect()
    }

    /// The columns to write, for the server `data_id`.
    pub fn into_columns(self, data_id: &str) -> ActiveModel {
        ActiveModel {
            guild_id: Set(Some(data_id.to_string())),
            name: Set(self.name),
            drops: Set(json!(self.drops)),
            first_kill_item_name: Set(self.first_item),
            first_kill_role_id: Set(self.first_role),
            first_kill_title_id: Set(self.first_title),
            win_title_id: Set(self.win_title),
            ..self.others
        }
    }
}

/// A chance between 0 and 1, to the thousandth. It is stored as a fraction
/// but typed as a percentage: both are read. `None` for no chance at all.
fn chance(stored: Option<&Value>) -> Option<f64> {
    let stored = number(stored).filter(|chance| *chance > 0.0)?;
    let fraction = if stored > 1.0 { stored / 100.0 } else { stored };
    Some(((fraction * 1000.0).round() / 1000.0).min(1.0))
}

/// What a monster drops. The first monsters stored it as JSON text, later
/// ones as a list: both are read.
pub fn drops_in(stored: &Value) -> Vec<DroppedItem> {
    let parsed;
    let list = match stored {
        Value::String(text) => {
            parsed = serde_json::from_str::<Value>(text).unwrap_or(Value::Null);
            &parsed
        }
        other => other,
    };
    list.as_array().map_or_else(Vec::new, |list| readable(list))
}

/// The drops of `list`, without those that have no name or no chance.
fn readable(list: &[Value]) -> Vec<DroppedItem> {
    list.iter()
        .filter_map(|drop| {
            let name = text(drop.get("itemName"));
            let chance = chance(drop.get("chance"))?;
            if name.is_empty() {
                return None;
            }
            let emoji = Some(text(drop.get("emoji"))).filter(|emoji| !emoji.is_empty());
            let coins = number(drop.get("coinBonus"))
                .map_or(0, |coins| coins.trunc().clamp(0.0, MOST_COINS) as i64);
            Some(DroppedItem {
                item_name: name.to_string(),
                emoji: emoji.unwrap_or(USUAL_LOOT_EMOJI).to_string(),
                chance,
                coin_bonus: coins,
            })
        })
        .collect()
}
