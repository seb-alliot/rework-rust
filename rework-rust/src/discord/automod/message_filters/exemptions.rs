//! Whose messages the filters leave alone, and where.
use runique::prelude::{Arc, Duration, LazyLock};

use super::short_memory::ShortMemory;
use crate::refused;
use base_discord::{
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Member, Server},
};
use discord_shared::failures::Failed;
use entities_protection::auto_mod_config::Model as Filters;
use guild_automod::rule_simulation::is_covered;

/// The channels the server was read again for.
static LOOKED_FOR: LazyLock<ShortMemory<()>> =
    LazyLock::new(|| ShortMemory::new(Duration::from_secs(60)));

/// The server, with the channel `channel_id` even when it was just opened: without it,
/// nothing says what it is under nor who may do what there.
pub async fn server_with(guild_id: &str, channel_id: &str) -> Result<Arc<Option<Server>>, Failed> {
    let kept = server::server(guild_id).await.map_err(refused)?;
    let is_missing = (*kept)
        .as_ref()
        .is_some_and(|server| server.channel(channel_id).is_none());
    if !is_missing || LOOKED_FOR.recall(channel_id).is_some() {
        return Ok(kept);
    }
    LOOKED_FOR.keep(channel_id, ());
    server::read_again(guild_id).await.map_err(refused)
}

pub fn is_exempt(server: &Server, channel_id: &str, author: &Member, filters: &Filters) -> bool {
    let free_channels = filters.bypass_channels.as_deref().unwrap_or_default();
    let free_roles = filters.bypass_roles.as_deref().unwrap_or_default();
    server.grants(author, ADMINISTRATOR)
        || is_covered(server, channel_id, free_channels)
        || free_roles.iter().any(|id| author.has_role(id))
}
