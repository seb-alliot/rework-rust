//! An author who closes the replies to their confession, or opens them again.
use runique::prelude::*;

use super::{Place, channels::writable, shown, targets::channel_of};
use crate::settings::Settings;
use base_database::data_server::data_server;
use base_discord::requests::messages;
use entities_community_life::confession::{ActiveModel, Column, Entity};

/// `false` when the confession isn't the member's, or was removed.
pub async fn set_replies_open(
    place: Place<'_>,
    confession_id: &str,
    author_id: &str,
    is_open: bool,
) -> Result<bool, DbErr> {
    let (db, guild_id) = (&place.engine.db, place.guild_id);
    let data_id = data_server(db, guild_id).await;
    let changed = Entity::update_many()
        .set(ActiveModel {
            replies_open: Set(is_open),
            ..Default::default()
        })
        .filter(Column::Id.eq(confession_id))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::AuthorId.eq(author_id))
        .filter(Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    if changed.rows_affected == 0 {
        return Ok(false);
    }

    let confession = search!(Entity => Id eq confession_id).first(db).await?;
    let Some(confession) = confession else {
        return Ok(true);
    };
    let Some(message_id) = confession.message_id.as_deref() else {
        return Ok(true);
    };
    let settings = Settings::read_or_usual(db, guild_id).await?;
    let current = settings.channel_id.as_deref();
    if let Some(channel) = writable(guild_id, channel_of(&confession, current)).await {
        let message = shown::confession(&confession, place.lang);
        if let Err(error) = messages::edit(&channel.id, message_id, &message).await {
            tracing::warn!(%error, guild_id, "boutons d'une confession non mis à jour");
        }
    }
    Ok(true)
}
