//! The monsters Kotbo comes with, written once for every server
//! (`RPG_MONSTERS` in `rpgContent.ts`).
use runique::{
    prelude::{serde_json::Value, *},
    tokio::sync::Mutex,
    utils::aliases::ADb,
};

use entities_games::rpg_monster::{ActiveModel, Column, Entity};

const SHIPPED: &str = include_str!("shipped_monsters.json");

/// One writing at a time: the database takes twins, since an empty server
/// makes two rows different.
static WRITING: Mutex<()> = Mutex::const_new(());

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shipped {
    name: String,
    description: String,
    emoji: String,
    level: i32,
    health: i32,
    attack: i32,
    defense: i32,
    speed: i32,
    xp_reward: i32,
    coin_reward: i32,
    drops: Value,
    is_boss: bool,
    boss_respawn_hours: Option<i32>,
}

/// Writes them, unless another request just did.
pub(super) async fn write(db: &ADb) -> Result<(), DbErr> {
    let _alone = WRITING.lock().await;
    let is_written = Entity::find()
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.is_null())
        .into_tuple::<String>()
        .one(db)
        .await?
        .is_some();
    if is_written {
        return Ok(());
    }
    let shipped: Vec<Shipped> =
        serde_json::from_str(SHIPPED).map_err(|error| DbErr::Custom(error.to_string()))?;
    let rows = shipped.into_iter().map(|monster| ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(None),
        name: Set(monster.name),
        description: Set(monster.description),
        emoji: Set(monster.emoji),
        level: Set(monster.level),
        health: Set(monster.health),
        attack: Set(monster.attack),
        defense: Set(monster.defense),
        speed: Set(monster.speed),
        xp_reward: Set(monster.xp_reward),
        coin_reward: Set(monster.coin_reward),
        drops: Set(monster.drops),
        is_boss: Set(monster.is_boss),
        boss_respawn_hours: Set(monster.boss_respawn_hours),
        ..Default::default()
    });
    let written = Entity::insert_many(rows).exec_without_returning(db).await?;
    tracing::info!(written, "monstres livrés ajoutés au bestiaire global");
    Ok(())
}
