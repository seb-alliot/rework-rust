//! Writing at an address that holds its own secret, as the one of an interaction does: the
//! crates of the bot answer there without the rest of this one knowing about it.
use reqwest::{Method, Response};
use runique::prelude::{
    Deserialize, Serialize,
    serde_json::{self, Value},
};

use super::{
    api::{change_by_secret, change_by_secret_with_files, read, remove_by_secret},
    attached_files::{AttachedFile, Form},
    messages::{Message, as_sent, unwritable},
};
use crate::{DiscordError, Refusal};

/// The message as Discord takes it.
pub async fn written_as_json(message: &Message) -> Result<Value, DiscordError> {
    as_sent(message).await
}

/// Sends `body` to `path`, with the `files` it names.
pub async fn send<B: Serialize>(
    method: Method,
    path: &str,
    body: &B,
    files: &[AttachedFile],
) -> Result<(), Refusal> {
    answer_to(method, path, body, files).await?;
    Ok(())
}

/// [`send`] for a new message; gives its identifier.
pub async fn send_new<B: Serialize>(
    path: &str,
    body: &B,
    files: &[AttachedFile],
) -> Result<String, Refusal> {
    send_and_locate(Method::POST, path, body, files).await
}

/// [`send`] for a message; gives its identifier.
pub async fn send_and_locate<B: Serialize>(
    method: Method,
    path: &str,
    body: &B,
    files: &[AttachedFile],
) -> Result<String, Refusal> {
    #[derive(Deserialize)]
    struct Sent {
        id: String,
    }

    let answer = answer_to(method, path, body, files).await?;
    Ok(read::<Sent>(answer).await?.id)
}

/// Removes what is at `path`.
pub async fn remove(path: &str) -> Result<(), DiscordError> {
    remove_by_secret(path, "").await
}

async fn answer_to<B: Serialize>(
    method: Method,
    path: &str,
    body: &B,
    files: &[AttachedFile],
) -> Result<Response, Refusal> {
    if files.is_empty() {
        return change_by_secret(method, path, body).await;
    }
    let body = serde_json::to_vec(body).map_err(unwritable)?;
    change_by_secret_with_files(method, path, Form::of_message(&body, files)).await
}
