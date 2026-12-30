//! Writing at an address that holds its own secret, as the one of an interaction does: the
//! crates of the bot answer there without the rest of this one knowing about it.
use reqwest::Method;
use runique::prelude::{
    Serialize,
    serde_json::{self, Value},
};

use super::{
    api::{change_by_secret, change_by_secret_with_files},
    attached_files::{AttachedFile, Form},
    messages::{Message, converted, unwritable},
};
use crate::{DiscordError, Refusal, server_content::emojis::Emojis};

/// The message as Discord takes it.
pub async fn written_as_json(message: &Message) -> Result<Value, DiscordError> {
    converted(message.written()?, &Emojis::of_discord().await)
}

/// Sends `body` to `path`, with the `files` it names.
pub async fn send<B: Serialize>(
    method: Method,
    path: &str,
    body: &B,
    files: &[AttachedFile],
) -> Result<(), Refusal> {
    if files.is_empty() {
        change_by_secret(method, path, body).await?;
    } else {
        let body = serde_json::to_vec(body).map_err(unwritable)?;
        change_by_secret_with_files(method, path, Form::of_message(&body, files)).await?;
    }
    Ok(())
}
