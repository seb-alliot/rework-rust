//! Removing a confession or a reply: its message goes, its row stays with its author.
use runique::prelude::*;

use super::{
    Place,
    reply_thread::{is_thread, unarchive},
    shown::staff_line,
    targets::{Found, Target, find},
};
use crate::settings::Settings;
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::messages,
    server_content::{channel_changes, channels},
};
use base_writing::bot_texts::said_with;
use entities_community_life::{confession, confession_reply as reply};

pub enum Removal {
    Done,
    /// Marked as removed, but the bot couldn't remove the message.
    MessageKept,
    NotFound,
    Already,
}

/// Whether `user_id` may remove it is for the caller to check.
pub async fn remove(place: Place<'_>, target: &Target, user_id: &str) -> Result<Removal, DbErr> {
    let (db, guild_id) = (&place.engine.db, place.guild_id);
    let Some(found) = find(db, guild_id, target).await? else {
        return Ok(Removal::NotFound);
    };
    if !mark(db, &found, user_id).await? {
        return Ok(Removal::Already);
    }

    let settings = Settings::read_or_usual(db, guild_id).await?;
    let is_gone = match found.message_id() {
        Some(message_id) => {
            let channel_id = found.channel_id(settings.channel_id.as_deref());
            let is_gone = remove_message(guild_id, channel_id, message_id).await;
            if !found.is_reply() {
                remove_thread(guild_id, message_id).await;
            }
            is_gone
        }
        None => true,
    };

    let label = found.label(place.lang);
    // Naming the author who takes back their own text would tell who wrote it.
    let line = if user_id == found.author_id() {
        said_with(place.lang, "conf_log_withdrawn", &[("target", &label)])
    } else {
        let staff = format!("<@{user_id}>");
        let values = [("target", label.as_str()), ("staff", staff.as_str())];
        said_with(place.lang, "conf_log_deleted", &values)
    };
    staff_line(place, &settings, line, None).await;
    Ok(if is_gone {
        Removal::Done
    } else {
        Removal::MessageKept
    })
}

/// Marks it as removed; `false` when it already was.
async fn mark(db: &ADb, found: &Found, user_id: &str) -> Result<bool, DbErr> {
    let (at, by) = (Set(Some(now())), Set(Some(user_id.to_string())));
    let marked = if found.is_reply() {
        reply::Entity::update_many()
            .set(reply::ActiveModel {
                deleted_at: at,
                deleted_by: by,
                ..Default::default()
            })
            .filter(reply::Column::Id.eq(found.id()))
            .filter(reply::Column::DeletedAt.is_null())
            .exec(db)
            .await?
    } else {
        confession::Entity::update_many()
            .set(confession::ActiveModel {
                deleted_at: at,
                deleted_by: by,
                ..Default::default()
            })
            .filter(confession::Column::Id.eq(found.id()))
            .filter(confession::Column::DeletedAt.is_null())
            .exec(db)
            .await?
    };
    Ok(marked.rows_affected > 0)
}

/// Whether the message is gone, by the bot or before it.
async fn remove_message(guild_id: &str, channel_id: Option<&str>, message_id: &str) -> bool {
    let Some(channel_id) = channel_id else {
        return false;
    };
    let removed = async {
        let channel = channels::read(channel_id).await?;
        let owner = channel.as_ref().and_then(|found| found.guild_id.as_deref());
        // In a network, it may be the message of another server.
        if channel.is_some() && owner != Some(guild_id) {
            return Ok(false);
        }
        let is_in_thread = channel.is_some_and(|channel| channel.is_thread());
        match messages::remove(channel_id, message_id, "").await {
            // Discord removes nothing from an archived thread.
            Err(_) if is_in_thread => {
                unarchive(channel_id).await?;
                messages::remove(channel_id, message_id, "").await?;
            }
            removed => removed?,
        }
        Ok::<_, DiscordError>(true)
    };
    match removed.await {
        Ok(is_gone) => is_gone,
        Err(error) => {
            tracing::warn!(%error, guild_id, "message d'une confession non supprimé");
            false
        }
    }
}

/// The replies go with the confession.
async fn remove_thread(guild_id: &str, thread_id: &str) {
    let removed = async {
        if is_thread(guild_id, thread_id).await? {
            channel_changes::remove(thread_id, "").await?;
        }
        Ok::<_, DiscordError>(())
    };
    if let Err(error) = removed.await {
        tracing::warn!(%error, guild_id, "fil d'une confession non supprimé");
    }
}
