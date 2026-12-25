//! `GET /economy/monsters/export`: the monsters of the server as a file
//! another server may import.
//!
//! The shipped monsters belong to no server. A server changing one writes
//! its own under the same name, which hides the original.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::bestiary::Bestiary;
use crate::{enter, formulaires::drops_in};
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_games::rpg_monster::Model;
use guild_core::{access::InGuild, network::data_server};

const FORMAT: &str = "kotbo-bestiary";
const VERSION: u8 = 1;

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
        "drops": drops_in(&monster.drops),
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BestiaryExportAnswer<'a> {
    pub format: &'a str,
    pub version: u8,
    pub exported_at: String,
    pub monsters: Vec<Value>,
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

    let bestiary = Bestiary::of_server(db, &data_id).await?;
    let monsters: Vec<Value> = bestiary.shown().map(exported).collect();
    Ok(Json(BestiaryExportAnswer {
        format: FORMAT,
        version: VERSION,
        exported_at: iso_date(&Utc::now().naive_utc()),
        monsters,
    })
    .into_response())
}
