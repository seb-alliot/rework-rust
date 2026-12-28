//! The bans of a server.
use runique::prelude::Deserialize;

use crate::{
    DiscordError,
    requests::{api::as_bot, checked_id},
    server_content::server::User,
};

#[derive(Deserialize)]
pub struct Ban {
    pub user: User,
    pub reason: Option<String>,
}

/// The ban of an account, `None` when it has none.
pub async fn of(guild_id: &str, user_id: &str) -> Result<Option<Ban>, DiscordError> {
    match as_bot(&path_of(guild_id, user_id)?).await {
        Ok(ban) => Ok(Some(ban)),
        Err(DiscordError::Refused(404)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// All the bans, asked a thousand at a time.
pub async fn all(guild_id: &str) -> Result<Vec<Ban>, DiscordError> {
    const MOST_AT_ONCE: usize = 1000;

    let guild_id = checked_id(guild_id)?;
    let mut bans: Vec<Ban> = Vec::new();
    loop {
        let after = bans.last().map_or("0", |ban| ban.user.id.as_str());
        let path = format!("/guilds/{guild_id}/bans?limit={MOST_AT_ONCE}&after={after}");
        let page: Vec<Ban> = as_bot(&path).await?;
        let is_last = page.len() < MOST_AT_ONCE;
        bans.extend(page);
        if is_last {
            return Ok(bans);
        }
    }
}

pub(super) fn path_of(guild_id: &str, user_id: &str) -> Result<String, DiscordError> {
    Ok(format!(
        "/guilds/{}/bans/{}",
        checked_id(guild_id)?,
        checked_id(user_id)?
    ))
}
