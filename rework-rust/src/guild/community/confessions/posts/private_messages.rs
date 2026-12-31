//! What the bot tells an author alone.
use runique::prelude::tracing;

use super::Place;
use base_discord::requests::messages::{self, Message};
use base_writing::bot_texts::said_with;

/// Who takes no private message isn't told.
pub(super) async fn tell(place: Place<'_>, user_id: &str, told: String, server: &str) {
    let sent_from = said_with(place.lang, "y3_patch_sent_from", &[("server", server)]);
    if let Err(error) = messages::tell(user_id, Message::text(told), &sent_from).await {
        let guild_id = place.guild_id;
        tracing::debug!(%error, guild_id, "auteur d'une confession non prévenu");
    }
}
