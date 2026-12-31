//! The same question put to each provider in its own words.
use reqwest::{RequestBuilder, Response as Received, header::HeaderMap};
use runique::{
    prelude::{
        serde_json::{Value, from_str, json},
        *,
    },
    serde::de::DeserializeOwned,
};

use super::{Access, Question};
use crate::providers::{ANTHROPIC, ANTHROPIC_VERSION, HTTP, LONGEST_DETAIL, base_of};
use base_writing::sent_values::Filled;

const ANTHROPIC_MESSAGES: &str = "https://api.anthropic.com/v1/messages?beta=true";
const ANTHROPIC_MODEL: &str = "claude-opus-5-5";
/// Another model of Anthropic answers when the first declines.
const WITH_FALLBACK: &str = "server-side-fallback-2026-07-01";
const WITH_SCHEMA: &str = "structured-outputs-2025-12-15";
/// How long an answer may take, and how many times Anthropic is asked again.
const ANTHROPIC_PATIENCE: Duration = Duration::from_secs(600);
const PATIENCE: Duration = Duration::from_secs(120);
const MOST_RETRIES: u32 = 2;

/// Why there is no answer. The texts are for the logs: they never hold the key.
pub(super) enum Unanswered {
    KeyRefused,
    Busy,
    /// The provider doesn't take the request, often because of the model chosen.
    NotAccepted(String),
    /// The model won't answer this.
    Declined,
    /// The answer stops before its end.
    Cut,
    Failed(String),
}

fn failed(why: impl ToString) -> Unanswered {
    Unanswered::Failed(why.to_string())
}

pub(super) async fn text(access: &Access, question: &Question) -> Result<String, Unanswered> {
    if access.provider != ANTHROPIC {
        return Ok(ask_like_openai(access, question, None).await?.text);
    }
    let answer = ask_anthropic(access, question, None).await?;
    if answer.stop_reason.as_deref() == Some("refusal") {
        return Err(Unanswered::Declined);
    }
    let text: String = answer.texts().collect();
    match text.trim() {
        "" => Err(failed("réponse vide")),
        text => Ok(text.to_string()),
    }
}

pub(super) async fn json<T: DeserializeOwned>(
    access: &Access,
    question: &Question,
    schema: &Value,
) -> Result<T, Unanswered> {
    let written = if access.provider == ANTHROPIC {
        let answer = ask_anthropic(access, question, Some(schema)).await?;
        // Looked at before the text: a JSON that was cut can't be read.
        match answer.stop_reason.as_deref() {
            Some("refusal") => return Err(Unanswered::Declined),
            Some("max_tokens") => return Err(Unanswered::Cut),
            _ => {}
        }
        let first = answer.texts().next().map(str::to_string);
        first.ok_or_else(|| failed("réponse vide"))?
    } else {
        let answer = ask_like_openai(access, question, Some(schema)).await?;
        if answer.is_cut {
            return Err(Unanswered::Cut);
        }
        answer.text
    };
    // The provider isn't taken at its word: the shape is checked here. The error isn't
    // logged whole, it could quote the answer.
    from_str(&written).map_err(|_| failed("réponse hors schéma"))
}

/// What an answer that isn't a success means. Any other refusal of the request counts as
/// `NotAccepted`; Anthropic only says so with a 400.
async fn why_refused(provider: &str, answer: Received) -> Unanswered {
    let status = answer.status();
    let detail = answer.text().await.unwrap_or_default();
    let detail: String = detail.chars().take(LONGEST_DETAIL).collect();
    let why = format!("{provider} {status} {detail}");
    let is_not_accepted = if provider == ANTHROPIC {
        status == StatusCode::BAD_REQUEST
    } else {
        status.is_client_error()
    };
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Unanswered::KeyRefused,
        StatusCode::TOO_MANY_REQUESTS => Unanswered::Busy,
        _ if is_not_accepted => Unanswered::NotAccepted(why),
        _ => Unanswered::Failed(why),
    }
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    stop_reason: Option<String>,
    #[serde(default)]
    content: Vec<Block>,
}

/// A piece of an answer: only those of type `text` are read.
#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    text: Option<String>,
}

impl Block {
    fn said(&self) -> Option<&str> {
        self.text.as_deref().filter(|_| self.kind == "text")
    }
}

impl Message {
    fn texts(&self) -> impl Iterator<Item = &str> {
        self.content.iter().filter_map(Block::said)
    }
}

async fn ask_anthropic(
    access: &Access,
    question: &Question,
    schema: Option<&Value>,
) -> Result<Message, Unanswered> {
    // Short tasks, and someone waits: a low effort is enough.
    let mut output = json!({ "effort": "low" });
    let mut features = WITH_FALLBACK.to_string();
    if let Some(schema) = schema {
        output["format"] = json!({ "type": "json_schema", "schema": schema });
        features = format!("{features},{WITH_SCHEMA}");
    }
    let body = json!({
        "model": ANTHROPIC_MODEL,
        "max_tokens": question.most_tokens,
        "fallbacks": "default",
        "system": question.system,
        "messages": [{
            "role": "user",
            "content": [{ "type": "text", "text": question.text }],
        }],
        "output_config": output,
    });
    let request = || {
        HTTP.post(ANTHROPIC_MESSAGES)
            .timeout(ANTHROPIC_PATIENCE)
            .header("x-api-key", &access.key)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .header("anthropic-beta", &features)
            .json(&body)
    };
    let answer = send_again(request).await?;
    if !answer.status().is_success() {
        return Err(why_refused(ANTHROPIC, answer).await);
    }
    answer.json().await.map_err(failed)
}

/// Sends `request`, again when Anthropic is out of reach or asks for it.
async fn send_again(request: impl Fn() -> RequestBuilder) -> Result<Received, Unanswered> {
    let mut retries = 0;
    loop {
        let answer = request().send().await;
        let asked_wait = match &answer {
            Ok(answer) if !may_try_again(answer) => None,
            Ok(answer) => Some(wait_asked(answer.headers())),
            Err(_) => Some(None),
        };
        let Some(asked_wait) = asked_wait.filter(|_| retries < MOST_RETRIES) else {
            return answer.map_err(failed);
        };
        let usual = Duration::from_millis(500 << retries);
        tokio::time::sleep(asked_wait.unwrap_or(usual)).await;
        retries += 1;
    }
}

fn may_try_again(answer: &Received) -> bool {
    let told = answer.headers().get("x-should-retry");
    match told.and_then(|told| told.to_str().ok()) {
        Some("true") => true,
        Some("false") => false,
        _ => {
            let status = answer.status();
            matches!(
                status,
                StatusCode::REQUEST_TIMEOUT | StatusCode::CONFLICT | StatusCode::TOO_MANY_REQUESTS
            ) || status.is_server_error()
        }
    }
}

/// How long the provider asks to wait, in seconds.
fn wait_asked(headers: &HeaderMap) -> Option<Duration> {
    let seconds: f64 = headers.get("retry-after")?.to_str().ok()?.parse().ok()?;
    let wait = Duration::try_from_secs_f64(seconds).ok()?;
    (!wait.is_zero()).then_some(wait)
}

/// What the providers that speak like OpenAI answer.
struct Chat {
    text: String,
    is_cut: bool,
}

#[derive(Deserialize)]
struct Choices {
    #[serde(default)]
    choices: Vec<Choice>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Choice {
    finish_reason: Option<String>,
    message: Option<Said>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Said {
    refusal: Option<String>,
    content: Option<Content>,
}

/// The models of Mistral that reason answer in pieces.
#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Whole(String),
    Pieces(Vec<Block>),
}

impl Chat {
    fn of(answer: Choices) -> Result<Self, Unanswered> {
        let choice = answer.choices.into_iter().next().unwrap_or_default();
        let said = choice.message.unwrap_or_default();
        let ended = choice.finish_reason.unwrap_or_default();
        let is_declined = said.refusal.is_some_and(|why| !why.is_empty());
        if is_declined || ended == "content_filter" {
            return Err(Unanswered::Declined);
        }
        let text = match said.content {
            Some(Content::Whole(text)) => text,
            Some(Content::Pieces(pieces)) => pieces.iter().filter_map(Block::said).collect(),
            None => String::new(),
        };
        match text.trim() {
            "" => Err(failed("réponse vide")),
            text => Ok(Self {
                text: text.to_string(),
                is_cut: ended == "length",
            }),
        }
    }
}

async fn ask_like_openai(
    access: &Access,
    question: &Question,
    schema: Option<&Value>,
) -> Result<Chat, Unanswered> {
    let provider = access.provider.as_str();
    let base = base_of(provider).ok_or_else(|| failed("fournisseur inconnu"))?;
    let model = access.model.filled();
    let model = model.ok_or_else(|| Unanswered::NotAccepted("aucun modèle choisi".to_string()))?;
    let mut body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": question.system },
            { "role": "user", "content": question.text },
        ],
    });
    if let Some(schema) = schema {
        body["response_format"] = json!({
            "type": "json_schema",
            "json_schema": { "name": "reponse", "strict": true, "schema": schema },
        });
    }
    let request = HTTP
        .post(format!("{base}/chat/completions"))
        .timeout(PATIENCE)
        .bearer_auth(&access.key)
        .json(&body);
    let answer = request.send().await.map_err(failed)?;
    if !answer.status().is_success() {
        return Err(why_refused(provider, answer).await);
    }
    Chat::of(answer.json().await.map_err(failed)?)
}
