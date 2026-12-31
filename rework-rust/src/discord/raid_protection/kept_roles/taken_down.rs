//! Taking down the roles of a member who leaves.
use runique::prelude::*;

use super::is_kept;
use crate::refused;
use base_database::db::{create_or_change, now};
use base_discord::server_content::server;
use base_redis::member_directory;
use discord_shared::failures::Failed;
use entities_protection::{
    member_role_snapshot::{ActiveModel, Column, Entity},
    raid_protection_config::Model,
};

/// Discord doesn't say which roles they had: what was known of them does. Someone nobody
/// had met yet has nothing to be kept.
pub async fn keep(engine: &AEngine, settings: &Model, user_id: &str) -> Result<(), Failed> {
    if !settings.role_persist_enabled {
        return Ok(());
    }
    let guild_id = settings.guild_id.as_str();
    let mut known = member_directory::members(engine, guild_id, &[user_id]).await;
    let had = known.remove(user_id).map(|member| member.last_roles());
    let had = had.unwrap_or_default();
    let server = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    let kept = server.roles.iter().filter(|role| had.contains(&role.id));
    let kept = kept.filter(|role| is_kept(settings, server, role));

    // Roles still there were not given back during this stay (captcha failed, bot stopped):
    // leaving once more must not lose them.
    let db = &engine.db;
    let due = search!(Entity => GuildId eq guild_id, UserId eq user_id)
        .first(db)
        .await?;
    let mut role_ids = due.and_then(|due| due.role_ids).unwrap_or_default();
    for role in kept {
        if !role_ids.contains(&role.id) {
            role_ids.push(role.id.clone());
        }
    }
    if role_ids.is_empty() {
        return Ok(());
    }
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        role_ids: Set(Some(role_ids)),
        left_at: Set(now()),
    };
    create_or_change(db, row, &[Column::GuildId, Column::UserId]).await?;
    Ok(())
}
