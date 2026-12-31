//! What the Hub of Hugging Face says of a repository or an author.
use reqwest::{Client, StatusCode};
use runique::prelude::*;

use super::formulaires::{AUTHOR, DATASET, SPACE};
use base_settings::text as setting;

const HUB: &str = "https://huggingface.co";
const PATIENCE: Duration = Duration::from_secs(10);

struct Hub {
    http: Client,
    /// It raises what the Hub lets through, nothing more: everything asked is public.
    token: Option<String>,
}

static HUGGING_FACE: LazyLock<Hub> = LazyLock::new(|| Hub {
    http: Client::builder()
        .user_agent("Kotbo")
        .timeout(PATIENCE)
        .build()
        .expect("the HTTP client can be built"),
    token: setting("HF_TOKEN"),
});

#[derive(Deserialize)]
struct Described {
    private: Option<bool>,
}

impl Hub {
    /// What it says at `path`; `None` when there is nothing there.
    async fn read(&self, path: &str) -> Option<Described> {
        let mut request = self.http.get(format!("{HUB}{path}"));
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        let read = async {
            let answer = request.send().await?.error_for_status()?;
            answer.json::<Described>().await
        };
        match read.await {
            Ok(described) => Some(described),
            Err(error) => {
                if error.status() != Some(StatusCode::NOT_FOUND) {
                    tracing::warn!(%error, path, "Hugging Face n'a pas répondu à une vérification");
                }
                None
            }
        }
    }
}

/// Whether what is to be followed exists for everyone: the token may see private
/// repositories, which mustn't be told of in a channel. `target` holds nothing an
/// address would have to escape.
pub async fn is_public(kind: &str, target: &str) -> bool {
    let hub = &*HUGGING_FACE;
    if kind == AUTHOR {
        let member = format!("/api/users/{target}/overview");
        let organization = format!("/api/organizations/{target}/overview");
        return hub.read(&member).await.is_some() || hub.read(&organization).await.is_some();
    }
    let section = match kind {
        DATASET => "datasets",
        SPACE => "spaces",
        _ => "models",
    };
    let described = hub.read(&format!("/api/{section}/{target}")).await;
    described.is_some_and(|described| described.private != Some(true))
}
