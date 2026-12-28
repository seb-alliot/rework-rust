//! What the bot does to a member: Discord's rights and ranks are checked first.
pub mod bans;
pub mod nickname_and_voice;
pub mod own_identity;
pub mod roles;
pub mod sanctions;

use crate::{
    DiscordError,
    requests::checked_id,
    server_content::server::{self, Member},
};

/// What Discord answers to who isn't allowed.
const NOT_ALLOWED: DiscordError = DiscordError::Refused(403);

fn path_of(guild_id: &str, user_id: &str) -> Result<String, DiscordError> {
    Ok(format!(
        "/guilds/{}/members/{}",
        checked_id(guild_id)?,
        checked_id(user_id)?
    ))
}

/// The member as they are now, refused as Discord does for who isn't there.
async fn present(guild_id: &str, user_id: &str) -> Result<Member, DiscordError> {
    let member = server::ask_member(guild_id, user_id).await?;
    member.ok_or(DiscordError::Refused(404))
}

fn allowed(is_allowed: bool) -> Result<(), DiscordError> {
    if is_allowed { Ok(()) } else { Err(NOT_ALLOWED) }
}
