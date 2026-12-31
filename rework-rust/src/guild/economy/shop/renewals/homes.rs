//! Which server of a network a purchase is about: its shop is kept under the main one,
//! while the member and the role may be on another.
use runique::prelude::*;

use base_discord::{DiscordError, rights::reach::BotReach, server_content::server};
use guild_birthdays::sharing::servers_of;

/// `first`, then the other servers that use the shop of `data_id`.
pub async fn homes_of(db: &ADb, first: &str, data_id: &str) -> Result<Vec<String>, DbErr> {
    let sharing = servers_of(db, data_id).await?;
    let others = sharing.into_iter().filter(|id| id != first);
    Ok([first.to_string()].into_iter().chain(others).collect())
}

/// The one that has the role; `None` once the role is gone.
pub async fn home_of_role<'a>(
    servers: &'a [String],
    role_id: &str,
) -> Result<Option<&'a str>, DiscordError> {
    for guild_id in servers {
        match BotReach::with_roles(guild_id, &[role_id]).await {
            Ok(reach) if reach.knows(role_id) => return Ok(Some(guild_id)),
            // The bot isn't there.
            Ok(_) | Err(DiscordError::Refused(404)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(None)
}

/// The one the member is on, which has the role when there is one to give.
pub async fn home_of_member<'a>(
    servers: &'a [String],
    user_id: &str,
    role_id: Option<&str>,
) -> Result<Option<&'a str>, DiscordError> {
    if let Some(role_id) = role_id {
        let home = home_of_role(servers, role_id).await?;
        return match home {
            Some(guild_id) if is_on(guild_id, user_id).await? => Ok(home),
            _ => Ok(None),
        };
    }
    for guild_id in servers {
        if is_on(guild_id, user_id).await? {
            return Ok(Some(guild_id));
        }
    }
    Ok(None)
}

pub async fn is_on(guild_id: &str, user_id: &str) -> Result<bool, DiscordError> {
    Ok(server::member(guild_id, user_id).await?.is_some())
}
