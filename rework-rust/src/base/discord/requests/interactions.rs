//! Answering what a member does with the bot: a command typed, a button pressed, a form
//! sent. Each has its own address, which holds a secret and closes after fifteen minutes.
use reqwest::Method;
use runique::prelude::{
    Serialize,
    serde_json::{self, Value, json},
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
const UPDATE_LATER: u8 = 6;
const UPDATE: u8 = 7;
const SUGGESTIONS: u8 = 8;
const FORM: u8 = 9;

/// Discord refuses a longer list whole.
const MOST_SUGGESTIONS: usize = 25;

/// Where an interaction is answered.
pub struct InteractionAddress {
    first_answer: String,
    messages: String,
}

/// One way to complete the option being typed.
#[derive(Clone, Serialize)]
pub struct Suggestion {
    /// What is shown, a hundred characters at the most like the value.
    pub name: String,
    pub value: String,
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
        let data = written(message, is_private).await?;
        self.begin(MESSAGE, Some(data), &message.files).await
    }

    /// Shows that the bot is thinking; [`Self::edit_answer`] then says what it thought.
    pub async fn answer_later(&self, is_private: bool) -> Result<(), Refusal> {
        let data = is_private.then(|| json!({ "flags": PRIVATE }));
        self.begin(MESSAGE_LATER, data, &[]).await
    }

    /// Writes over the message whose button or menu was used.
    pub async fn update(&self, message: &Message) -> Result<(), Refusal> {
        let data = written(message, false).await?;
        self.begin(UPDATE, Some(data), &message.files).await
    }

    /// Shows nothing; [`Self::edit_answer`] then changes the message.
    pub async fn update_later(&self) -> Result<(), Refusal> {
        self.begin(UPDATE_LATER, None, &[]).await
    }

    pub async fn open_form<F: Serialize>(&self, form: &F) -> Result<(), Refusal> {
        let data = serde_json::to_value(form).map_err(unwritable)?;
        self.begin(FORM, Some(data), &[]).await
    }

    /// Completes the option being typed; what is past the twenty-fifth is left out.
    pub async fn suggest(&self, suggestions: &[Suggestion]) -> Result<(), Refusal> {
        let shown = &suggestions[..suggestions.len().min(MOST_SUGGESTIONS)];
        let data = json!({ "choices": shown });
        self.begin(SUGGESTIONS, Some(data), &[]).await
    }

    async fn begin(
        &self,
        kind: u8,
        data: Option<Value>,
        files: &[AttachedFile],
    ) -> Result<(), Refusal> {
        let answer = FirstAnswer { kind, data };
        send(Method::POST, &self.first_answer, &answer, files).await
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
