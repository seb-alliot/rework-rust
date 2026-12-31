//! A message leaving the starboard, for one of these reasons, which the automations are
//! told: `STAFF`, `GUARD`, `BELOW_THRESHOLD`, `SOURCE_DELETED`.
use runique::{
    prelude::*,
    sea_orm::{Condition, UpdateMany},
};

use crate::written;
use base_bot::told::{
    business_events::{BusinessEvent, announce},
    live_updates::{self, tell_pages},
};
use base_database::db::now;
use base_discord::requests::messages;
use entities_progression::starboard_entry::{Column, Entity, Model};

/// Forgets the copies posted, before they are removed.
pub(crate) fn detached() -> UpdateMany<Entity> {
    let nothing = || Expr::value(None::<String>);
    Entity::update_many()
        .col_expr(Column::StarMessageId, nothing())
        .col_expr(Column::StarChannelId, nothing())
        .col_expr(Column::PostedAt, Expr::value(None::<NaiveDateTime>))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
}

/// Says that a message left the starboard, and removes its copy there. The row already
/// has it no more. A copy without a channel of its own is in `board_id`.
pub(crate) async fn remove_copy(
    guild_id: &str,
    entry: &Model,
    board_id: Option<&str>,
    reason: &str,
) {
    let Some(copy_id) = written(&entry.star_message_id) else {
        return;
    };
    let event = BusinessEvent::StarboardRemoved {
        entry_id: entry.id.clone(),
        author_id: entry.author_id.clone(),
        channel_id: entry.channel_id.clone(),
        message_id: entry.message_id.clone(),
        reason: reason.to_string(),
        score: i64::from(entry.score),
    };
    announce(guild_id, &event);
    let Some(channel_id) = written(&entry.star_channel_id).or(board_id) else {
        return;
    };
    if let Err(error) = messages::remove(channel_id, copy_id, "").await {
        tracing::warn!(%error, copy_id, "message à la une non supprimé");
    }
}

/// Takes the copy of a message off, and keeps its row. Nothing for a message that has
/// none, or whose copy somebody else is taking off.
pub(crate) async fn withdraw(
    db: &ADb,
    guild_id: &str,
    entry: &Model,
    board_id: Option<&str>,
    reason: &str,
) -> Result<(), DbErr> {
    let Some(copy_id) = written(&entry.star_message_id) else {
        return Ok(());
    };
    let left = detached()
        .filter(Column::Id.eq(entry.id.as_str()))
        .filter(Column::StarMessageId.eq(copy_id))
        .exec(db)
        .await?;
    if left.rows_affected > 0 {
        remove_copy(guild_id, entry, board_id, reason).await;
        tell_pages(guild_id, live_updates::STARBOARD);
    }
    Ok(())
}

/// The message itself is gone: its copy leads nowhere, and its row goes too.
pub(crate) async fn forget(
    db: &ADb,
    guild_id: &str,
    entry: &Model,
    board_id: Option<&str>,
) -> Result<(), DbErr> {
    let forgotten = Entity::delete_many()
        .filter(Column::Id.eq(entry.id.as_str()))
        .exec_with_returning(db)
        .await?;
    // As it was when it went: a copy may have been posted since `entry` was read.
    for entry in &forgotten {
        remove_copy(guild_id, entry, board_id, "SOURCE_DELETED").await;
        tell_pages(guild_id, live_updates::STARBOARD);
    }
    Ok(())
}

/// Messages were deleted on Discord: those that were shown leave the starboard. A copy
/// deleted by hand is only forgotten: the next vote posts it again.
pub async fn follow_deletion(
    db: &ADb,
    guild_id: &str,
    message_ids: &[String],
    board_id: Option<&str>,
) -> Result<(), DbErr> {
    let ids = || message_ids.iter().map(String::as_str);
    let concerned = Condition::any()
        .add(Column::MessageId.is_in(ids()))
        .add(Column::StarMessageId.is_in(ids()));
    let entries = search!(Entity => GuildId eq guild_id)
        .filter(concerned)
        .all(db)
        .await?;
    for entry in &entries {
        if message_ids.contains(&entry.message_id) {
            forget(db, guild_id, entry, board_id).await?;
            continue;
        }
        let forgotten = detached()
            .filter(Column::Id.eq(entry.id.as_str()))
            .filter(Column::StarMessageId.is_in(ids()))
            .exec(db)
            .await?;
        if forgotten.rows_affected > 0 {
            tell_pages(guild_id, live_updates::STARBOARD);
        }
    }
    Ok(())
}
