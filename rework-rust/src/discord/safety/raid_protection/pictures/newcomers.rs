//! Who wrote too little on the server for a QR code or a picture full of words to be usual
//! from them.
// Bot: scamFilterService.ts, `isNewcomer`.
use runique::prelude::*;

use base_database::data_server::data_server;
use discord_automod::message_filters::posted::Posted;
use entities_protection::raid_protection_config::Model as Settings;
use entities_servers::member_profile::{Column, Entity};

/// Somebody nothing is known of is one.
pub async fn is_author_one(posted: &Posted<'_>, settings: &Settings) -> bool {
    let (db, user_id) = (&posted.engine.db, posted.author.id());
    let data_id = data_server(db, posted.guild_id).await;
    let count = search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .column(Column::MessageCount)
        .into_tuple::<i32>()
        .one(db)
        .await;
    let count = count.unwrap_or_else(|error| {
        tracing::warn!(%error, user_id, "messages du membre illisibles");
        None
    });
    count.unwrap_or(0) <= settings.scam_qr_trusted_messages
}
