//! Threads opened, joined and closed. They are renamed and removed as the
//! channels are.
use reqwest::Method;
use runique::prelude::{Deserialize, Serialize};

use super::{
    channels::path_of,
    server::{Channel, kind},
};
use crate::{
    DiscordError, Refusal,
    requests::{
        api::{as_bot, change, change_at, change_or_why, read},
        checked_id,
    },
};

/// A thread to open.
#[derive(Clone, Default)]
pub struct NewThread<'a> {
    pub name: &'a str,
    /// Seen only by those added to it, and by who manages the threads.
    pub is_private: bool,
    /// Whether its members can add others, in a private one.
    pub is_open_to_invites: bool,
    /// An hour, a day, three days or a week; Discord's own value when it isn't
    /// said.
    pub minutes_before_archive: Option<u32>,
}

#[derive(Serialize)]
struct Opened<'a> {
    name: &'a str,
    /// Discord knows it by itself for a thread on a message.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    kind: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    invitable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    auto_archive_duration: Option<u32>,
}

/// Opens a thread in `channel`; gives its identifier.
pub async fn open(
    channel_id: &str,
    channel_kind: u8,
    thread: &NewThread<'_>,
    reason: &str,
) -> Result<String, DiscordError> {
    Ok(open_or_why(channel_id, channel_kind, thread, reason).await?)
}

/// [`open`], with the reason Discord gives for a refusal: too many threads going on.
pub async fn open_or_why(
    channel_id: &str,
    channel_kind: u8,
    thread: &NewThread<'_>,
    reason: &str,
) -> Result<String, Refusal> {
    let kind = match channel_kind {
        _ if thread.is_private => kind::PRIVATE_THREAD,
        kind::ANNOUNCEMENT => kind::ANNOUNCEMENT_THREAD,
        _ => kind::PUBLIC_THREAD,
    };
    let opened = Opened {
        name: thread.name,
        kind: Some(kind),
        invitable: thread.is_private.then_some(thread.is_open_to_invites),
        auto_archive_duration: thread.minutes_before_archive,
    };
    let path = format!("{}/threads", path_of(channel_id)?);
    open_at(&path, &opened, reason).await
}

/// Opens a thread on a message; gives its identifier.
pub async fn open_on(
    channel_id: &str,
    message_id: &str,
    thread: &NewThread<'_>,
    reason: &str,
) -> Result<String, DiscordError> {
    let opened = Opened {
        name: thread.name,
        kind: None,
        invitable: None,
        auto_archive_duration: thread.minutes_before_archive,
    };
    let message_id = checked_id(message_id)?;
    let path = format!("{}/messages/{message_id}/threads", path_of(channel_id)?);
    Ok(open_at(&path, &opened, reason).await?)
}

async fn open_at(path: &str, opened: &Opened<'_>, reason: &str) -> Result<String, Refusal> {
    #[derive(Deserialize)]
    struct Thread {
        id: String,
    }

    let answer = change_or_why(Method::POST, path, opened, reason).await?;
    Ok(read::<Thread>(answer).await?.id)
}

pub async fn add_member(thread_id: &str, user_id: &str) -> Result<(), DiscordError> {
    let user_id = checked_id(user_id)?;
    let path = format!("{}/thread-members/{user_id}", path_of(thread_id)?);
    Ok(change_at(Method::PUT, &path, "").await?)
}

/// What becomes of a thread; what isn't said stays.
#[derive(Clone, Copy, Default, Serialize)]
pub struct ThreadState {
    /// Only who manages the threads writes in it.
    #[serde(rename = "locked", skip_serializing_if = "Option::is_none")]
    pub is_locked: Option<bool>,
    #[serde(rename = "archived", skip_serializing_if = "Option::is_none")]
    pub is_archived: Option<bool>,
}

/// Locks, archives or opens a thread again. An archived thread takes no other
/// change: both are said together.
pub async fn set_state(
    thread_id: &str,
    state: ThreadState,
    reason: &str,
) -> Result<(), DiscordError> {
    change(Method::PATCH, &path_of(thread_id)?, &state, reason).await?;
    Ok(())
}

/// The last public threads archived in the channel, a hundred at the most. Those
/// still open are among the channels of the server.
pub async fn archived(channel_id: &str) -> Result<Vec<Channel>, DiscordError> {
    archived_among(channel_id, "public").await
}

/// The same of the private ones, which the bot sees when it manages the threads.
pub async fn archived_private(channel_id: &str) -> Result<Vec<Channel>, DiscordError> {
    archived_among(channel_id, "private").await
}

async fn archived_among(channel_id: &str, which: &str) -> Result<Vec<Channel>, DiscordError> {
    #[derive(Deserialize)]
    struct Archived {
        threads: Vec<Channel>,
    }

    let path = format!(
        "{}/threads/archived/{which}?limit=100",
        path_of(channel_id)?
    );
    Ok(as_bot::<Archived>(&path).await?.threads)
}
