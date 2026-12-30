//! Answering what a member does with the bot: a command typed. Each has its own
//! address, which holds a secret and closes after fifteen minutes.
use reqwest::Method;
use runique::prelude::{
    Serialize,
    serde_json::{self, Value},
};

use super::{
    api::{change_by_secret, change_by_secret_with_files},
    attached_files::{AttachedFile, Form},
    checked_id,
    messages::{Message, converted, unwritable},
};
use crate::{DiscordError, Refusal, server_content::emojis::Emojis};

/// Only the member who asked sees the message.
const PRIVATE: u64 = 1 << 6;

const MESSAGE: u8 = 4;
const MESSAGE_LATER: u8 = 5;

/// Where an interaction is answered.
pub struct InteractionAddress {
    first_answer: String,
    messages: String,
}

#[derive(Serialize)]
struct FirstAnswer {
    #[serde(rename = "type")]
    kind: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
}

impl InteractionAddress {
    pub fn new(id: &str, application_id: &str, token: &str) -> Result<Self, DiscordError> {
        let token = runique::urlencoding::encode(token);
        Ok(Self {
            first_answer: format!("/interactions/{}/{token}/callback", checked_id(id)?),
            messages: format!("/webhooks/{}/{token}", checked_id(application_id)?),
        })
    }

    /// Answers at once: Discord waits three seconds.
    pub async fn answer(&self, message: &Message, is_private: bool) -> Result<(), Refusal> {
        let answer = FirstAnswer {
            kind: MESSAGE,
            data: Some(written(message, is_private).await?),
        };
        send(Method::POST, &self.first_answer, &answer, &message.files).await
    }

    /// Shows that the bot is thinking; [`Self::edit_answer`] then says what it thought.
    pub async fn answer_later(&self) -> Result<(), Refusal> {
        let answer = FirstAnswer {
            kind: MESSAGE_LATER,
            data: None,
        };
        send(Method::POST, &self.first_answer, &answer, &[]).await
    }

    /// Writes `message` over the answer.
    pub async fn edit_answer(&self, message: &Message) -> Result<(), Refusal> {
        let path = format!("{}/messages/@original", self.messages);
        let written = written(message, false).await?;
        send(Method::PATCH, &path, &written, &message.files).await
    }

    /// Another message, after the answer.
    pub async fn follow_up(&self, message: &Message, is_private: bool) -> Result<(), Refusal> {
        let written = written(message, is_private).await?;
        send(Method::POST, &self.messages, &written, &message.files).await
    }
}

async fn written(message: &Message, is_private: bool) -> Result<Value, DiscordError> {
    let mut written = converted(message.written()?, &Emojis::of_discord().await)?;
    if is_private && let Value::Object(written) = &mut written {
        let flags = written.get("flags").and_then(Value::as_u64).unwrap_or(0);
        written.insert("flags".to_owned(), Value::from(flags | PRIVATE));
    }
    Ok(written)
}

async fn send<B: Serialize>(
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
