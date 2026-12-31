//! The thread the replies of a confession are in: only the bot writes there.
use runique::prelude::tracing;

use super::{Place, channels::writable, targets::channel_of};
use crate::settings::Settings;
use base_discord::{
    DiscordError,
    requests::messages::{self, Message},
    server_content::{
        channels,
        threads::{self, NewThread, ThreadState},
    },
};
use base_writing::bot_texts::said_with;
use entities_community_life::confession;

const MINUTES_IN_DAY: u32 = 24 * 60;

/// The thread of the confession, opened at its first reply. It has the identifier of the
/// message it is on. `None` when the confession has no channel left.
pub(super) async fn thread_of(
    place: Place<'_>,
    confession: &confession::Model,
    settings: &Settings,
) -> Result<Option<String>, DiscordError> {
    let guild_id = place.guild_id;
    let Some(message_id) = confession.message_id.as_deref() else {
        return Ok(None);
    };
    if is_thread(guild_id, message_id).await? {
        return Ok(Some(message_id.to_string()));
    }
    let current = settings.channel_id.as_deref();
    let Some(channel) = writable(guild_id, channel_of(confession, current)).await else {
        return Ok(None);
    };
    let number = confession.number.to_string();
    let thread = NewThread {
        name: &said_with(place.lang, "conf_title", &[("number", &number)]),
        minutes_before_archive: Some(MINUTES_IN_DAY),
        ..NewThread::default()
    };
    let thread_id = match threads::open_on(&channel.id, message_id, &thread, "").await {
        Ok(thread_id) => thread_id,
        // Another first reply just opened it.
        Err(_) if is_thread(guild_id, message_id).await? => {
            return Ok(Some(message_id.to_string()));
        }
        Err(error) => return Err(error),
    };
    // A reply typed in the thread itself would show the name of its author.
    let locked = ThreadState {
        is_locked: Some(true),
        ..ThreadState::default()
    };
    if let Err(error) = threads::set_state(&thread_id, locked, "").await {
        tracing::warn!(%error, guild_id, "fil d'une confession non verrouillé");
    }
    Ok(Some(thread_id))
}

/// Whether there is a thread of the server under this identifier.
pub(super) async fn is_thread(guild_id: &str, id: &str) -> Result<bool, DiscordError> {
    let found = channels::read(id).await?;
    Ok(found.is_some_and(|found| found.is_thread() && found.guild_id.as_deref() == Some(guild_id)))
}

/// Posts in the thread, opened again if it was archived meanwhile.
pub(super) async fn post_in(thread_id: &str, message: &Message) -> Result<String, DiscordError> {
    const THREAD_IS_ARCHIVED: u32 = 50083;

    match messages::post_or_why(thread_id, message).await {
        Err(refusal) if refusal.code == Some(THREAD_IS_ARCHIVED) => {
            unarchive(thread_id).await?;
            messages::post(thread_id, message).await
        }
        posted => Ok(posted?),
    }
}

pub(super) async fn unarchive(thread_id: &str) -> Result<(), DiscordError> {
    let open = ThreadState {
        is_archived: Some(false),
        ..ThreadState::default()
    };
    threads::set_state(thread_id, open, "").await
}
