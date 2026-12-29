//! What the staff picks for the bot to write in or to give.
use super::server::{self, Server};
use crate::DiscordError;

/// Whether the channels and the roles named are the server's: one of another server would
/// send the bot there. What was made a moment ago is looked for again.
pub async fn are_of_server(
    guild_id: &str,
    channel_ids: &[&str],
    role_ids: &[&str],
) -> Result<bool, DiscordError> {
    if channel_ids.is_empty() && role_ids.is_empty() {
        return Ok(true);
    }
    let has_all = |server: &Server| {
        channel_ids.iter().all(|id| server.channel(id).is_some())
            && role_ids
                .iter()
                .all(|id| server.roles.iter().any(|role| role.id == *id))
    };
    let known = server::server(guild_id).await?;
    if (*known).as_ref().is_some_and(has_all) {
        return Ok(true);
    }
    let known = server::read_again(guild_id).await?;
    Ok((*known).as_ref().is_some_and(has_all))
}
