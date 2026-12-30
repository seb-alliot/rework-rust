//! What the bot tells an author alone.
use runique::prelude::tracing;

use super::{Place, said_with};
use base_discord::{
    requests::messages::{self, Message},
    server_content::server,
};

pub(super) async fn server_name(guild_id: &str) -> String {
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    server.map_or_else(String::new, |server| server.name.clone())
}

/// Who takes no private message isn't told.
pub(super) async fn tell(place: Place<'_>, user_id: &str, told: String, server: &str) {
    let sent_from = said_with(place.lang, "y3_patch_sent_from", &[("server", server)]);
    if let Err(error) = messages::tell(user_id, Message::text(told), &sent_from).await {
        let guild_id = place.guild_id;
        tracing::debug!(%error, guild_id, "auteur d'une confession non prévenu");
    }
}
