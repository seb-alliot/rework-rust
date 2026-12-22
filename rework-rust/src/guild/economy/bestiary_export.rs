//! `GET /economy/monsters/export`: the monsters of the server as a file
//! another server may import.
//!
//! The shipped monsters belong to no server. A server changing one writes
//! its own under the same name, which hides the original.
use runique::prelude::*;
use sea_orm::Condition;
use serde_json::{Value, json};

use super::enter;
use crate::{
    common::{format::iso_date, response::Failure, sent_values::number},
    entities::rpg_monster::{Column, Entity, Model},
    guild::{access::InGuild, network::data_server},
};

const FORMAT: &str = "kotbo-bestiary";
const VERSION: u8 = 1;
const USUAL_EMOJI: &str = "📦";
const MOST_COINS: f64 = 1_000_000.0;

/// A chance between 0 and 1, to the thousandth. It is stored as a fraction
/// but typed as a percentage: both are read. `None` for no chance at all.
fn chance(stored: Option<&Value>) -> Option<f64> {
    let stored = number(stored).filter(|chance| *chance > 0.0)?;
    let fraction = if stored > 1.0 { stored / 100.0 } else { stored };
    Some(((fraction * 1000.0).round() / 1000.0).min(1.0))
}

/// A text of a drop without the spaces around it, empty when it isn't one.
fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).map_or("", str::trim)
}

/// What a monster drops. The first monsters stored it as JSON text, later
/// ones as a list: both are read. A drop without a name or a chance is left
/// out.
fn drops(stored: &Value) -> Vec<Value> {
    let parsed;
    let list = match stored {
        Value::String(text) => {
            parsed = serde_json::from_str::<Value>(text).unwrap_or(Value::Null);
            &parsed
        }
        other => other,
    };
    let Some(list) = list.as_array() else {
        return Vec::new();
    };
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
            Some(json!({
                "itemName": name,
                "emoji": emoji.unwrap_or(USUAL_EMOJI),
                "chance": chance,
                "coinBonus": coins,
            }))
        })
        .collect()
}

/// A monster as the file carries it. A role or a title only exists on its
/// own server: exported, it would point at nothing elsewhere.
fn exported(monster: &Model) -> Value {
    json!({
        "name": monster.name,
        "description": monster.description,
        "emoji": monster.emoji,
        "level": monster.level,
        "health": monster.health,
        "attack": monster.attack,
        "defense": monster.defense,
        "speed": monster.speed,
        "xpReward": monster.xp_reward,
        "coinReward": monster.coin_reward,
        "drops": drops(&monster.drops),
        "isBoss": monster.is_boss,
        "bossRespawnHours": monster.boss_respawn_hours,
        "clanPoints": monster.clan_points,
        "firstKillCoinReward": monster.first_kill_coin_reward,
        "firstKillXpReward": monster.first_kill_xp_reward,
        "firstKillItemName": monster.first_kill_item_name,
        "firstKillClanPoints": monster.first_kill_clan_points,
        "firstKillRoleId": null,
        "firstKillTitleId": null,
        "winTitleId": null,
        "enabled": monster.enabled,
    })
}

/// `GET /economy/monsters/export`, by level then by name, the monsters the
/// server switched off included.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let monsters = Entity::find()
        .filter(
            Condition::any()
                .add(Column::GuildId.is_null())
                .add(Column::GuildId.eq(data_id)),
        )
        .order_by_asc(Column::Level)
        .order_by_asc(Column::Name)
        .all(db)
        .await?;
    let rewritten: HashSet<&str> = monsters
        .iter()
        .filter(|monster| monster.guild_id.is_some())
        .map(|monster| monster.name.as_str())
        .collect();
    let monsters: Vec<Value> = monsters
        .iter()
        .filter(|monster| monster.guild_id.is_some() || !rewritten.contains(monster.name.as_str()))
        .map(exported)
        .collect();
    Ok(Json(json!({
        "format": FORMAT,
        "version": VERSION,
        "exportedAt": iso_date(&Utc::now().naive_utc()),
        "monsters": monsters,
    }))
    .into_response())
}
