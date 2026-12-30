//! The invitations of the servers: who came by which one, and what each asks of who uses
//! it.
mod invite;
mod memory;
pub mod rules;
mod saved;

use runique::prelude::*;
use twilight_model::gateway::event::Event;

pub use self::{invite::Invite, memory::used_by_newcomer};
use crate::LOGS;
use base_bot::presence;
use discord_shared::{failures::Failed, module::Heard, owner, servers, voice};

pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let db = &heard.engine.db;
    match &heard.event {
        Event::InviteCreate(made) => {
            let invite = Invite::from(&**made);
            let written = saved::write_one(db, &made.guild_id.to_string(), &invite).await;
            memory::learn(made.guild_id.get(), invite).await;
            written?;
        }
        Event::InviteDelete(gone) => {
            memory::mark_gone(gone.guild_id.get(), &gone.code).await;
            saved::mark_deleted(db, &gone.code).await?;
        }
        _ => {}
    }
    Ok(())
}

/// Every minute: reads the invitations of the servers never read yet, one server after the
/// other. Their next newcomers can then be told apart.
pub async fn read_new_servers(engine: &AEngine) -> Result<(), Failed> {
    let places = voice::kept(servers::is_served_here);
    for guild_id in places.into_keys() {
        if !owner::has(LOGS) || presence::is_blocked() {
            return Ok(());
        }
        let Ok(guild) = guild_id.parse() else {
            continue;
        };
        if !servers::ran_lately(engine, &guild_id, LOGS).await? {
            memory::forget(guild);
            continue;
        }
        if let Some(invites) = memory::first_read(guild).await
            && let Err(error) = saved::write_all(&engine.db, &guild_id, &invites).await
        {
            tracing::warn!(%error, guild_id, "invitations du serveur non enregistrées");
        }
    }
    Ok(())
}
