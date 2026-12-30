//! The members who accept the rules Discord shows them on arrival (membership screening).
use runique::prelude::*;
use twilight_model::gateway::payload::incoming::MemberUpdate;

use crate::consent;
use base_database::db::now;
use base_redis::shared_with_bot::{forget_key, keep, kept};
use entities_servers::member_profile::{ActiveModel, Column, Entity};
use guild_core::network::data_server;

/// Some take their time: past it, that they accept isn't noted.
const KEPT_SECONDS: u64 = 30 * 24 * 3600;

fn key(guild_id: &str, member_id: &str) -> String {
    format!("screening-pending:{guild_id}:{member_id}")
}

/// Discord doesn't say later that the member was still to accept: a restart must not
/// forget it.
pub async fn begin(engine: &AEngine, guild_id: &str, member: u64) {
    let key = key(guild_id, &member.to_string());
    keep(engine, &key, &true, KEPT_SECONDS).await;
}

/// Gone: they start over if they come back.
pub async fn forget(engine: &AEngine, guild_id: &str, member: u64) {
    forget_key(engine, &key(guild_id, &member.to_string())).await;
}

/// `was_pending` is `None` when nobody remembers.
pub async fn follow(
    engine: &AEngine,
    guild_id: &str,
    update: &MemberUpdate,
    was_pending: Option<bool>,
) -> Result<(), DbErr> {
    if update.pending || was_pending == Some(false) {
        return Ok(());
    }
    let member_id = update.user.id.to_string();
    let key = key(guild_id, &member_id);
    if was_pending.is_none() && kept(engine, &key).await.is_none() {
        return Ok(());
    }
    forget_key(engine, &key).await;
    if !consent::is_counted(engine, guild_id).await {
        return Ok(());
    }
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    Entity::update_many()
        .set(ActiveModel {
            onboarding_completed_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(member_id))
        .filter(Column::OnboardingCompletedAt.is_null())
        .exec(db)
        .await?;
    Ok(())
}
