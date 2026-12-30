//! The lock on administrator permissions: what is given by hand, out of the bot, is taken
//! back unless the server trusts who did it; and who destroys a lot at once loses the
//! roles that let them. The requests held back by the commands are made by the TypeScript
//! bot, and answered here.
// Bot: moderation/adminLockService.ts.
pub mod answers;
mod breaker;
mod bursts;
mod grants;
mod insisting;
pub mod notices;
mod settings;
mod trust;
mod windows;

use runique::prelude::tracing;
use twilight_model::gateway::event::Event;

use crate::refused;
use base_discord::server_content::server;
use discord_shared::{failures::Failed, module::Heard};
use insisting::insisting;

/// What the journal of the server tells, as it is written.
pub async fn on_entry(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::GuildAuditLogEntryCreate(entry)) = (&heard.guild_id, &heard.event)
    else {
        return Ok(());
    };
    let Some(actor_id) = entry.user_id.map(|id| id.to_string()) else {
        return Ok(());
    };
    let grant = grants::made_by(entry);
    let is_destructive = bursts::is_destructive(entry.action_type);
    if grant.is_none() && !is_destructive {
        return Ok(());
    }
    // What the lock does is written there too.
    if insisting(server::bot_id).await.map_err(refused)? == actor_id {
        return Ok(());
    }
    let db = &heard.engine.db;
    let Some(settings) = settings::read(db, guild_id).await? else {
        return Ok(());
    };
    // Counted before anything is undone, which takes a while.
    let is_burst = is_destructive
        && settings.burst_suspend_enabled
        && bursts::is_one(guild_id, &actor_id, &settings);

    let undone = match grant.filter(|_| settings.admin_lock_enabled) {
        Some(grant) => grants::undo(db, guild_id, &settings, &actor_id, grant).await,
        None => Ok(()),
    };
    if is_burst && let Err(failure) = bursts::suspend(db, guild_id, &settings, &actor_id).await {
        tracing::error!(%failure, guild_id, actor_id, "rôles d'une rafale non retirés");
    }
    undone
}
