//! The name a member has on the server, and the voice channel they are in.
use reqwest::Method;
use runique::prelude::Serialize;

use super::{allowed, path_of, present};
use crate::{
    DiscordError,
    requests::{
        api::{change, change_or_why},
        checked_id,
    },
    rights::{permissions::MOVE_MEMBERS, reach::BotReach},
    server_content::server,
};

/// Names the member on the server, the bot too; `None` gives them back the name
/// of their account.
pub async fn rename(
    guild_id: &str,
    user_id: &str,
    name: Option<&str>,
    reason: &str,
) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct Nickname<'a> {
        nick: Option<&'a str>,
    }

    let path = if server::bot_id().await? == user_id {
        format!("/guilds/{}/members/@me", checked_id(guild_id)?)
    } else {
        let target = present(guild_id, user_id).await?;
        allowed(BotReach::on(guild_id).await?.may_rename(&target))?;
        path_of(guild_id, user_id)?
    };
    change(Method::PATCH, &path, &Nickname { nick: name }, reason).await?;
    Ok(())
}

/// Takes the member out of their voice channel; one who is in none is no
/// failure.
pub async fn disconnect(guild_id: &str, user_id: &str, reason: &str) -> Result<(), DiscordError> {
    const NOT_IN_VOICE: u32 = 40032;

    #[derive(Serialize)]
    struct Nowhere {
        channel_id: Option<String>,
    }

    let path = path_of(guild_id, user_id)?;
    allowed(BotReach::on(guild_id).await?.has(MOVE_MEMBERS))?;
    let nowhere = Nowhere { channel_id: None };
    match change_or_why(Method::PATCH, &path, &nowhere, reason).await {
        Err(refusal) if refusal.code != Some(NOT_IN_VOICE) => Err(refusal.into()),
        _ => Ok(()),
    }
}
