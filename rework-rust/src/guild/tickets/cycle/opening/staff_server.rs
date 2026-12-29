//! The server of the staff, where some tickets live.
use std::sync::Arc;

use runique::{prelude::*, utils::aliases::ADb};

use base_discord::{
    DiscordError,
    server_content::server::{self, Server},
};
use entities_team::staff_server_link::{Entity, Model};

/// The link of the server to the one of its staff.
pub(super) async fn link(db: &ADb, guild_id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity => MainGuildId eq guild_id, Enabled eq true)
        .first(db)
        .await
}

/// The server of the staff, `None` when the bot isn't in it.
pub(super) async fn known(link: &Model) -> Result<Arc<Option<Server>>, DiscordError> {
    server::server(&link.staff_guild_id).await
}
