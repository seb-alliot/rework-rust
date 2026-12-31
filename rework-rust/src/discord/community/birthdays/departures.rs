//! Forgetting the date of who left.
use runique::prelude::*;
use twilight_model::gateway::event::Event;

use base_discord::server_content::server;
use discord_shared::{checks::failures::Failed, module::Heard, server::servers::is_served_here};
use guild_birthdays::{dates, sharing::servers_of};
use guild_core::network::data_server;

pub async fn forget_who_left(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MemberRemove(left)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let db = &heard.engine.db;
    let user_id = left.user.id.to_string();
    let data_id = data_server(db, guild_id).await;
    let servers = servers_of(db, &data_id).await?;
    // Discord is only asked about the other servers of a network, for a date that exists.
    let is_shared = servers.len() > 1;
    if is_shared && dates::of_member(db, guild_id, &user_id).await?.is_none() {
        return Ok(());
    }
    forget_if_gone(db, &data_id, &servers, Some(guild_id), &user_id).await?;
    Ok(())
}

/// Erases the date of who is on none of the `servers` sharing it; `left` is the one they
/// are known to have left. Where nobody can tell, the date stays.
pub async fn forget_if_gone(
    db: &ADb,
    data_id: &str,
    servers: &[String],
    left: Option<&str>,
    user_id: &str,
) -> Result<(), DbErr> {
    let mut is_sure = left.is_some();
    for guild_id in servers {
        if Some(guild_id.as_str()) == left {
            continue;
        }
        // Another bot serves it: this one can't see its members.
        if !is_served_here(guild_id) {
            return Ok(());
        }
        // Without the bot, a server celebrates nobody: it doesn't hold the date back.
        match server::ask_server(guild_id).await {
            Ok(Some(_)) => {}
            Ok(None) => continue,
            Err(_) => return Ok(()),
        }
        match server::ask_member(guild_id, user_id).await {
            Ok(None) => is_sure = true,
            Ok(Some(_)) | Err(_) => return Ok(()),
        }
    }
    if is_sure {
        dates::erase(db, data_id, servers, user_id).await?;
    }
    Ok(())
}
