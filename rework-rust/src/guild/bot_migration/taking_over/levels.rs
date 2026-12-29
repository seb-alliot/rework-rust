//! The levels: how they are earned, and the roles they give.
use runique::{prelude::*, sea_orm::TransactionTrait, utils::aliases::ADb};

use crate::{bots::profiles::LevelingProfile, findings::roles::LevelRole};
use base_cache::shared_with_bot::forget_key;
use base_database::db::{create_or_change, read_column};
use base_web::response::Failure;
use entities_progression::{level_config as config, level_role_reward as reward};
use guild_core::hold_server;

/// Nothing where levels already run: another curve would move every member at once.
pub async fn set_up(
    engine: &AEngine,
    guild_id: &str,
    profile: &LevelingProfile,
) -> Result<bool, Failure> {
    let db = &engine.db;
    let is_on: Option<bool> = read_column::<config::Entity, _>(
        db,
        config::Column::Enabled,
        (config::Column::GuildId, guild_id),
    )
    .await?;
    if is_on == Some(true) {
        return Ok(false);
    }
    let row = config::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        enabled: Set(true),
        xp_min: Set(profile.xp_min),
        xp_max: Set(profile.xp_max),
        cooldown_seconds: Set(profile.cooldown_seconds),
        vocal_xp_per_min: Set(profile.vocal_xp_per_min),
        curve_base_xp: Set(profile.curve_base_xp),
        curve_linear_xp: Set(profile.curve_linear_xp),
        curve_exponent: Set(profile.curve_exponent),
        ..Default::default()
    };
    create_or_change(db, row, &[config::Column::GuildId]).await?;
    for kept in ["level_config", "config"] {
        forget_key(engine, &format!("guild:{guild_id}:{kept}")).await;
    }
    Ok(true)
}

/// Only the levels that give no role yet.
pub async fn give_roles(db: &ADb, guild_id: &str, found: &[LevelRole]) -> Result<bool, Failure> {
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let rewarded: Vec<i32> = search!(reward::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(reward::Column::Level)
        .into_tuple()
        .all(&transaction)
        .await?;
    let missing: Vec<reward::ActiveModel> = found
        .iter()
        .filter(|found| !rewarded.contains(&found.level))
        .map(|found| reward::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_string()),
            level: Set(found.level),
            role_id: Set(found.role_id.clone()),
        })
        .collect();
    if missing.is_empty() {
        return Ok(false);
    }
    reward::Entity::insert_many(missing)
        .exec_without_returning(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(true)
}
