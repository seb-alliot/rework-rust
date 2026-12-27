//! What a page asks of the bot for its member: to read, to work out or to do.
use std::time::Duration;

use runique::{
    prelude::{serde_json::Value, *},
    serde::de::DeserializeOwned,
};

use super::member_visit::Visit;
use base_bot::relay::{Refusal, read_from_bot, read_from_bot_or_why, send_to_bot};
use tools::answers::refusal_texts;

/// What the bot is slower to answer is shown as unavailable.
const BOT_PATIENCE: Duration = Duration::from_secs(4);
/// For what the bot works out on demand.
const LONG_PATIENCE: Duration = Duration::from_secs(30);

fn api_of(guild_id: &str, path: &str) -> String {
    format!("/api/dashboard/guilds/{guild_id}{path}")
}

impl Visit {
    /// `path` of the server's API.
    pub(super) fn own_api(&self, path: &str) -> String {
        api_of(self.guild_id(), path)
    }

    /// What the bot answers at `path` of the server's API; `None` when it
    /// refuses, fails or takes too long: the page doesn't wait for it.
    pub async fn ask_bot<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        self.ask_bot_at(&self.own_api(path)).await
    }

    /// The same for what the member asked the bot to work out: the page waits
    /// longer.
    pub async fn ask_bot_to_work<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        self.ask_within(LONG_PATIENCE, &self.own_api(path)).await
    }

    /// The same for an API that isn't a server's.
    pub async fn ask_bot_at<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        self.ask_within(BOT_PATIENCE, path).await
    }

    /// Has the bot do what only it does, at `path` of the server's API. The form
    /// that asks for it has `data-asks-bot` (`swapped_forms.js`).
    pub async fn send_to_bot(
        &self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Result<Value, Refusal> {
        self.send_to_bot_at(method, &self.own_api(path), body).await
    }

    /// The same for an API that isn't a server's.
    pub async fn send_to_bot_at(
        &self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Result<Value, Refusal> {
        send_to_bot(&self.parts, method, path, body).await
    }

    /// The same for a page that tells the bot's refusals apart: the error says
    /// why, 504 when the bot takes too long.
    pub async fn ask_bot_or_why<T: DeserializeOwned>(&self, path: &str) -> Result<T, Refusal> {
        self.ask_bot_of_or_why(self.guild_id(), path).await
    }

    /// The same of another server, whose bot checks what the member may read there.
    pub async fn ask_bot_of_or_why<T: DeserializeOwned>(
        &self,
        guild_id: &str,
        path: &str,
    ) -> Result<T, Refusal> {
        let path = api_of(guild_id, path);
        match tokio::time::timeout(BOT_PATIENCE, read_from_bot_or_why(&self.parts, &path)).await {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(refusal)) => {
                if refusal.status != StatusCode::FORBIDDEN {
                    tracing::warn!(status = %refusal.status, path, "réponse du bot illisible pour une page");
                }
                Err(refusal)
            }
            Err(_) => {
                tracing::warn!(path, "réponse du bot trop longue pour une page");
                Err(StatusCode::GATEWAY_TIMEOUT.into())
            }
        }
    }

    /// The same as `ask_bot_to_work` for a page that shows why it has nothing: the
    /// error is what to tell the member.
    pub async fn ask_bot_to_work_or_say<T: DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<T, String> {
        let path = self.own_api(path);
        match tokio::time::timeout(LONG_PATIENCE, read_from_bot_or_why(&self.parts, &path)).await {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(refusal)) => {
                tracing::warn!(status = %refusal.status, path, "refus du bot affiché par une page");
                Err(refusal_texts::refusal_text(refusal))
            }
            Err(_) => {
                tracing::warn!(path, "réponse du bot trop longue pour une page");
                Err(refusal_texts::too_long())
            }
        }
    }

    async fn ask_within<T: DeserializeOwned>(&self, patience: Duration, path: &str) -> Option<T> {
        match tokio::time::timeout(patience, read_from_bot(&self.parts, path)).await {
            Ok(Ok(answer)) => Some(answer),
            // A section closed to the member isn't a failure.
            Ok(Err(StatusCode::FORBIDDEN)) => None,
            Ok(Err(status)) => {
                tracing::warn!(%status, path, "réponse du bot illisible pour une page");
                None
            }
            Err(_) => {
                tracing::warn!(path, "réponse du bot trop longue pour une page");
                None
            }
        }
    }
}
