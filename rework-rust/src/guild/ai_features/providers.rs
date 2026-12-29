//! Who runs the models. Their addresses are fixed: one a server would write could have
//! Kotbo call any host.
use reqwest::{Client, RequestBuilder, StatusCode, redirect::Policy};
use runique::prelude::*;

pub const ANTHROPIC: &str = "anthropic";
const OPENROUTER: &str = "openrouter";

pub const PROVIDERS: [&str; 6] = [ANTHROPIC, "openai", "mistral", "gemini", "groq", OPENROUTER];

const ANTHROPIC_MODELS: &str = "https://api.anthropic.com/v1/models?limit=100";
pub(crate) const ANTHROPIC_VERSION: &str = "2023-06-01";
/// How much of an answer goes to the logs.
pub(crate) const LONGEST_DETAIL: usize = 300;

pub(crate) static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(10))
        // The key isn't taken elsewhere.
        .redirect(Policy::none())
        .build()
        .expect("the HTTP client can be built")
});

/// Why the models couldn't be read.
pub(crate) enum Unread {
    /// The provider refuses the key.
    KeyRefused,
    /// Anything else, for the logs: it never holds the key.
    Unavailable(String),
}

#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    data: Vec<ListedModel>,
}

#[derive(Deserialize)]
struct ListedModel {
    id: Option<String>,
}

/// Those that all speak like OpenAI.
pub(crate) fn base_of(provider: &str) -> Option<&'static str> {
    Some(match provider {
        "openai" => "https://api.openai.com/v1",
        "mistral" => "https://api.mistral.ai/v1",
        "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai",
        "groq" => "https://api.groq.com/openai/v1",
        OPENROUTER => "https://openrouter.ai/api/v1",
        _ => return None,
    })
}

async fn ask(provider: &str, request: RequestBuilder) -> Result<reqwest::Response, Unread> {
    let unavailable = |why: String| Unread::Unavailable(format!("{provider} {why}"));
    let answer = request.send().await;
    let answer = answer.map_err(|error| unavailable(error.to_string()))?;
    let status = answer.status();
    if status.is_success() {
        return Ok(answer);
    }
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return Err(Unread::KeyRefused);
    }
    // Google answers 400 to a key it doesn't know.
    let is_refused = status.is_client_error() && status != StatusCode::TOO_MANY_REQUESTS;
    if provider != ANTHROPIC && is_refused {
        return Err(Unread::KeyRefused);
    }
    let detail: String = answer
        .text()
        .await
        .unwrap_or_default()
        .chars()
        .take(LONGEST_DETAIL)
        .collect();
    Err(unavailable(format!("{status} {detail}")))
}

/// The models `key` opens at `provider`: reading them checks it, and costs nothing.
pub(crate) async fn models(provider: &str, key: &str) -> Result<Vec<String>, Unread> {
    let base = base_of(provider);
    let request = match base {
        Some(base) => {
            // The list of OpenRouter is public: only the sheet of the key checks it.
            if provider == OPENROUTER {
                ask(provider, HTTP.get(format!("{base}/key")).bearer_auth(key)).await?;
            }
            HTTP.get(format!("{base}/models")).bearer_auth(key)
        }
        None => HTTP
            .get(ANTHROPIC_MODELS)
            .header("x-api-key", key)
            .header("anthropic-version", ANTHROPIC_VERSION),
    };
    let listed = ask(provider, request).await?.json::<Listed>().await;
    let listed = listed.map_err(|error| Unread::Unavailable(format!("{provider} {error}")))?;
    let mut models: Vec<String> = listed
        .data
        .into_iter()
        .filter_map(|model| model.id.filter(|id| !id.is_empty()))
        .collect();
    if base.is_some() {
        models.sort_unstable();
    }
    Ok(models)
}
