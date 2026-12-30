//! Answering what a member does with the bot: a command typed, a button pressed, a form
//! sent. Each has its own address, which holds a secret and closes after fifteen minutes.
use runique::prelude::{
    Method, Serialize,
    serde_json::{Value, json, to_value},
};

use base_discord::{
    DiscordError, Refusal,
    requests::{
        attached_files::AttachedFile,
        by_secret::{remove, send, send_and_locate, send_new, written_as_json},
        checked_id,
        messages::Message,
    },
};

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
#[derive(Clone)]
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

/// The same for an option that takes a whole number: Discord refuses it as a text.
#[derive(Clone, Serialize)]
pub struct SuggestedNumber {
    pub name: String,
    pub value: i64,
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
        let data = to_value(form).map_err(|error| {
            DiscordError::Unavailable(format!("formulaire impossible à écrire : {error}"))
        })?;
        self.begin(FORM, Some(data), &[]).await
    }

    /// Completes the option being typed; what is past the twenty-fifth is left out.
    pub async fn suggest(&self, suggestions: &[Suggestion]) -> Result<(), Refusal> {
        self.complete_with(suggestions).await
    }

    /// [`Self::suggest`] for an option that takes a whole number.
    pub async fn suggest_numbers(&self, suggestions: &[SuggestedNumber]) -> Result<(), Refusal> {
        self.complete_with(suggestions).await
    }

    async fn complete_with<S: Serialize>(&self, suggestions: &[S]) -> Result<(), Refusal> {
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

    /// [`Self::edit_answer`]; gives the identifier of the answer.
    pub async fn edit_answer_and_locate(&self, message: &Message) -> Result<String, Refusal> {
        let path = format!("{}/messages/@original", self.messages);
        let written = written(message, false).await?;
        send_and_locate(Method::PATCH, &path, &written, &message.files).await
    }

    /// Another message, after the answer; gives its identifier.
    pub async fn follow_up(&self, message: &Message, is_private: bool) -> Result<String, Refusal> {
        let written = written(message, is_private).await?;
        send_new(&self.messages, &written, &message.files).await
    }

    /// Removes one of its messages, a private one too; `@original` is the one answered.
    pub async fn remove(&self, message_id: &str) -> Result<(), DiscordError> {
        const ANSWERED: &str = "@original";

        if message_id != ANSWERED {
            checked_id(message_id)?;
        }
        remove(&format!("{}/messages/{message_id}", self.messages)).await
    }
}

async fn written(message: &Message, is_private: bool) -> Result<Value, DiscordError> {
    let mut written = written_as_json(message).await?;
    if is_private && let Value::Object(written) = &mut written {
        let flags = written.get("flags").and_then(Value::as_u64).unwrap_or(0);
        written.insert("flags".to_owned(), Value::from(flags | PRIVATE));
    }
    Ok(written)
}
