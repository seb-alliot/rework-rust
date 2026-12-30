//! `GET /economy/monsters/export`: the monsters of the server as a file
//! another server may import.
//!
//! The shipped monsters belong to no server. A server changing one writes
//! its own under the same name, which hides the original.
use runique::prelude::Serialize;
use runique::prelude::*;

use super::known_monsters::Bestiary;
use crate::{
    enter,
    formulaires::{DroppedItem, drops_in},
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::rpg_monster::{Entity, Model};
use guild_core::{access::InGuild, network::data_server_of};

const FORMAT: &str = "kotbo-bestiary";
const VERSION: u8 = 1;

/// A monster as the file carries it. A role or a title only exists on its
/// own server: exported, it would point at nothing elsewhere.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedMonster<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub emoji: &'a str,
    pub level: i32,
    pub health: i32,
    pub attack: i32,
    pub defense: i32,
    pub speed: i32,
    pub xp_reward: i32,
    pub coin_reward: i32,
    pub drops: Vec<DroppedItem>,
    pub is_boss: bool,
    pub boss_respawn_hours: Option<i32>,
    pub clan_points: i32,
    pub first_kill_coin_reward: i32,
    pub first_kill_xp_reward: i32,
    pub first_kill_item_name: Option<&'a str>,
    pub first_kill_clan_points: i32,
    pub first_kill_role_id: (),
    pub first_kill_title_id: (),
    pub win_title_id: (),
    pub enabled: bool,
}

fn exported(monster: &Model) -> ExportedMonster<'_> {
    ExportedMonster {
        name: &monster.name,
        description: &monster.description,
        emoji: &monster.emoji,
        level: monster.level,
        health: monster.health,
        attack: monster.attack,
        defense: monster.defense,
        speed: monster.speed,
        xp_reward: monster.xp_reward,
        coin_reward: monster.coin_reward,
        drops: drops_in(&monster.drops),
        is_boss: monster.is_boss,
        boss_respawn_hours: monster.boss_respawn_hours,
        clan_points: monster.clan_points,
        first_kill_coin_reward: monster.first_kill_coin_reward,
        first_kill_xp_reward: monster.first_kill_xp_reward,
        first_kill_item_name: monster.first_kill_item_name.as_deref(),
        first_kill_clan_points: monster.first_kill_clan_points,
        first_kill_role_id: (),
        first_kill_title_id: (),
        win_title_id: (),
        enabled: monster.enabled,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BestiaryExportAnswer<'a> {
    pub format: &'a str,
    pub version: u8,
    pub exported_at: String,
    pub monsters: Vec<ExportedMonster<'a>>,
}

/// `GET /economy/monsters/export`, by level then by name, the monsters the
/// server switched off included.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let bestiary: Bestiary = Bestiary::of_server(db, &data_id).await?;
    let monsters = bestiary.shown().map(exported).collect();
    Ok(Json(BestiaryExportAnswer {
        format: FORMAT,
        version: VERSION,
        exported_at: iso_date(&Utc::now().naive_utc()),
        monsters,
    })
    .into_response())
}
