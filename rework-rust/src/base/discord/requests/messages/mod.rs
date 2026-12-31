//! What the bot says in a channel, and what it does of a message there.
//!
//! Every message goes through `as_containers`, as `patchV2.ts` does in the bot:
//! its embeds become containers, and it notifies nobody unless it says so.
pub mod action_card;
mod as_containers;
pub mod components;
mod embed;
mod emoji_letters;
mod existing;
mod linked_titles;
mod mentions;
pub mod menus;
mod message;
mod private;
mod reactions;

use reqwest::Method;
use runique::prelude::{
    Deserialize, Serialize,
    serde_json::{self, Value},
};

use super::{
    api::{change, change_at, change_or_why, change_with_files, read as answer_of},
    attached_files::Form,
    checked_id,
};
use crate::{DiscordError, Refusal, server_content::emojis::Emojis};

pub use as_containers::container_with;
pub use embed::{Author, Embed};
pub use existing::{
    AttachedToMessage, Page, Posted, Writer, history, is_there, pin, pinned, read, remove,
    remove_many, unpin,
};
pub use mentions::Mentions;
pub use message::{Message, Reply};
pub use private::{SentInPrivate, tell, tell_and_locate};
pub use reactions::{react, who_reacted};

pub(super) use as_containers::{IS_CONTAINERS, converted};

/// What Discord says of a message just posted.
#[derive(Deserialize)]
struct Sent {
    id: String,
}

/// Posts `message` (`content`, `embeds`, `components`, `allowed_mentions`…) in
/// a channel, at Discord's pace.
pub async fn send<M: Serialize + ?Sized>(
    channel_id: &str,
    message: &M,
) -> Result<(), DiscordError> {
    let path = messages_of(channel_id)?;
    let message = serde_json::to_value(message).map_err(unwritable)?;
    let message = converted(message, &Emojis::of_discord().await)?;
    change(Method::POST, &path, &message, "").await?;
    Ok(())
}

/// Posts `message` in a channel or a thread; gives its identifier.
pub async fn post(channel_id: &str, message: &Message) -> Result<String, DiscordError> {
    Ok(post_or_why(channel_id, message).await?)
}

/// [`post`], with the reason Discord gives for a refusal.
pub async fn post_or_why(channel_id: &str, message: &Message) -> Result<String, Refusal> {
    let path = messages_of(channel_id)?;
    let written = as_sent(message).await?;
    write(Method::POST, &path, &written, message).await
}

/// [`post_or_why`] for a message already as Discord takes one: the staff wrote
/// its parts, or it was saved so.
pub async fn post_written(channel_id: &str, message: Value) -> Result<String, Refusal> {
    let path = messages_of(channel_id)?;
    let written = converted(message, &Emojis::of_discord().await)?;
    let answer = change_or_why(Method::POST, &path, &written, "").await?;
    Ok(answer_of::<Sent>(answer).await?.id)
}

/// [`edit`] for a message already as Discord takes one.
pub async fn edit_written(
    channel_id: &str,
    message_id: &str,
    mut message: Value,
) -> Result<(), Refusal> {
    let path = path_of(channel_id, message_id)?;
    let has_embeds = message
        .get("embeds")
        .and_then(Value::as_array)
        .is_some_and(|embeds| !embeds.is_empty());
    let has_text = message.get("content").is_some_and(Value::is_string);
    if has_text
        && !has_embeds
        && let Some(posted) = existing::read(channel_id, message_id).await?
        && posted.is_containers()
    {
        message = as_containers::text_over_containers(message)?;
    }
    let written = converted(message, &Emojis::of_discord().await)?;
    change_or_why(Method::PATCH, &path, &written, "").await?;
    Ok(())
}

/// Writes `message` over the one the bot posted. What it doesn't say stays, and
/// what Discord shows as containers can't go back to a plain message.
pub async fn edit(
    channel_id: &str,
    message_id: &str,
    message: &Message,
) -> Result<(), DiscordError> {
    Ok(edit_or_why(channel_id, message_id, message).await?)
}

/// Shows the bot as writing in the channel, for ten seconds.
pub async fn type_in(channel_id: &str) -> Result<(), DiscordError> {
    let path = format!("/channels/{}/typing", checked_id(channel_id)?);
    Ok(change_at(Method::POST, &path, "").await?)
}

/// [`edit`], with the reason Discord gives for a refusal.
pub async fn edit_or_why(
    channel_id: &str,
    message_id: &str,
    message: &Message,
) -> Result<(), Refusal> {
    let path = path_of(channel_id, message_id)?;
    let mut written = as_sent(message).await?;
    // Discord refuses a plain text over containers: only then is the message read.
    if message.is_only_text()
        && let Some(posted) = existing::read(channel_id, message_id).await?
        && posted.is_containers()
    {
        written = as_containers::text_over_containers(written)?;
    }
    write(Method::PATCH, &path, &written, message).await?;
    Ok(())
}

/// Writes `message` over the one of a panel, or posts it when it is gone; gives
/// its identifier.
// Bot: panelMessage.ts, `upsertPanelMessage`.
pub async fn edit_or_post(
    channel_id: &str,
    message_id: Option<&str>,
    message: &Message,
) -> Result<String, DiscordError> {
    if let Some(message_id) = message_id
        && is_there(channel_id, message_id).await?
    {
        edit(channel_id, message_id, message).await?;
        return Ok(message_id.to_owned());
    }
    post(channel_id, message).await
}

/// The message as Discord takes it, its embeds made containers unless it keeps them.
pub(super) async fn as_sent(message: &Message) -> Result<Value, DiscordError> {
    let written = message.written()?;
    if message.keeps_embeds {
        return Ok(written);
    }
    converted(written, &Emojis::of_discord().await)
}

/// Sends what is `written`, with the files of `message`.
async fn write(
    method: Method,
    path: &str,
    written: &Value,
    message: &Message,
) -> Result<String, Refusal> {
    let answer = if message.files.is_empty() {
        change_or_why(method, path, written, "").await?
    } else {
        let written = serde_json::to_vec(written).map_err(unwritable)?;
        let form = Form::of_message(&written, &message.files);
        change_with_files(method, path, form, "").await?
    };
    Ok(answer_of::<Sent>(answer).await?.id)
}

fn messages_of(channel_id: &str) -> Result<String, DiscordError> {
    Ok(format!("/channels/{}/messages", checked_id(channel_id)?))
}

fn path_of(channel_id: &str, message_id: &str) -> Result<String, DiscordError> {
    Ok(format!(
        "{}/{}",
        messages_of(channel_id)?,
        checked_id(message_id)?
    ))
}

pub(super) fn unwritable(error: serde_json::Error) -> DiscordError {
    DiscordError::Unavailable(format!("message impossible à écrire : {error}"))
}
