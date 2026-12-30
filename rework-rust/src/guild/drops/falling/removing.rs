//! The messages of the drops that are over go away after a while, on the servers that
//! chose so. The drop itself stays in the history.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::HANDLED_AT_ONCE;
use base_database::db::now;
use base_discord::{DiscordError, requests::messages::remove};
use entities_games::drop::{ActiveModel, Column, Entity};

/// Its identifier, the server whose data it is, its channel and its message, when it was
/// closed, and the minutes its message stays.
type Over = (String, String, String, String, NaiveDateTime, i32);

/// Removes the messages whose time has passed. All those that wait are read: one that
/// stays a day must not hide those due sooner.
pub(super) async fn remove_messages(db: &ADb, is_ours: fn(&str) -> bool) -> Result<(), DbErr> {
    let waiting: Vec<Over> =
        search!(Entity => ClosedAt not_null, MessageId not_null, DeleteAfterMinutes gt 0, asc ClosedAt)
            .into_select()
            .select_only()
            .columns([
                Column::Id,
                Column::GuildId,
                Column::ChannelId,
                Column::MessageId,
                Column::ClosedAt,
                Column::DeleteAfterMinutes,
            ])
            .into_tuple()
            .all(db)
            .await?;
    let now = now();
    let due = waiting
        .into_iter()
        .filter(|(_, guild_id, .., closed_at, stays)| {
            *closed_at + TimeDelta::minutes((*stays).into()) <= now && is_ours(guild_id)
        });

    let mut gone = Vec::new();
    for (drop_id, _, channel_id, message_id, ..) in due.take(HANDLED_AT_ONCE) {
        match remove(&channel_id, &message_id, "").await {
            // Tried again the next time.
            Err(DiscordError::Unavailable(error)) => {
                tracing::warn!(error, drop_id, "message d'un drop non supprimé");
            }
            // A channel closed to the bot would be asked every minute for ever.
            Ok(()) | Err(DiscordError::Refused(_)) => gone.push(drop_id),
        }
    }
    if gone.is_empty() {
        return Ok(());
    }
    Entity::update_many()
        .set(ActiveModel {
            message_id: Set(None),
            ..Default::default()
        })
        .filter(Column::Id.is_in(gone))
        .exec(db)
        .await?;
    Ok(())
}
