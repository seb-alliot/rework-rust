//! A member opening a page of a server: who they are, what the bot answers them,
//! and the page sent back.
use std::time::Duration;

use chrono_tz::Tz;
use runique::{
    axum::{
        body::Body,
        extract::{FromRequest, FromRequestParts, Request},
        http::{header, request::Parts},
    },
    http::request::Request as Page,
    prelude::*,
    serde::de::DeserializeOwned,
};

use crate::{
    bot::relay::{Refusal, read_from_bot, read_from_bot_or_why},
    common::db::read_column,
    entities::guild,
    guild::access::InGuild,
    pages::dashboard::{layout::page_frame::Shell, turned_away},
};

/// A page holds its member's data and their CSRF token.
const CACHE: &str = "private, no-store";
/// What the bot is slower to answer is shown as unavailable.
const BOT_PATIENCE: Duration = Duration::from_secs(4);
/// For what the bot works out on demand.
const LONG_PATIENCE: Duration = Duration::from_secs(30);
const DEFAULT_TIMEZONE: Tz = Tz::Europe__Paris;

/// Whoever can't open the page is sent elsewhere by the extractor.
pub struct Visit {
    pub member: InGuild,
    parts: Parts,
}

impl<S: Send + Sync> FromRequestParts<S> for Visit {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        match InGuild::from_request_parts(parts, state).await {
            Ok(member) => Ok(Self {
                member,
                parts: parts.clone(),
            }),
            Err(refusal) => Err(turned_away(refusal, &parts.uri)),
        }
    }
}

impl Visit {
    pub fn guild_id(&self) -> &str {
        &self.member.guild_id
    }

    /// What the bot answers at `path` of the server's API; `None` when it
    /// refuses, fails or takes too long: the page doesn't wait for it.
    pub async fn ask_bot<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        self.ask_bot_at(&format!("/api/dashboard/guilds/{}{path}", self.guild_id()))
            .await
    }

    /// The same for what the member asked the bot to work out: the page waits
    /// longer.
    pub async fn ask_bot_to_work<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        let path = format!("/api/dashboard/guilds/{}{path}", self.guild_id());
        self.ask_within(LONG_PATIENCE, &path).await
    }

    /// The same for an API that isn't a server's.
    pub async fn ask_bot_at<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        self.ask_within(BOT_PATIENCE, path).await
    }

    /// The same for a page that tells the bot's refusals apart: the error says
    /// why, 504 when the bot takes too long.
    pub async fn ask_bot_or_why<T: DeserializeOwned>(&self, path: &str) -> Result<T, Refusal> {
        let path = format!("/api/dashboard/guilds/{}{path}", self.guild_id());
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

    pub async fn timezone(&self, engine: &AEngine) -> Result<Tz, DbErr> {
        let name = read_column::<guild::Entity, String>(
            &engine.db,
            guild::Column::Timezone,
            (guild::Column::Id, self.guild_id()),
        )
        .await?;
        Ok(name
            .and_then(|name| name.parse().ok())
            .unwrap_or(DEFAULT_TIMEZONE))
    }

    /// The page `template`, which reads its content under `name`.
    pub async fn show<T: Serialize>(
        self,
        template: &str,
        shell: &Shell,
        name: &str,
        content: &T,
    ) -> Response {
        self.render(template, Some(shell), name, content).await
    }

    /// The same for a part of a page, asked by its script: nothing around it.
    pub async fn show_part<T: Serialize>(
        self,
        template: &str,
        name: &str,
        content: &T,
    ) -> Response {
        self.render(template, None, name, content).await
    }

    async fn render<T: Serialize>(
        self,
        template: &str,
        shell: Option<&Shell>,
        name: &str,
        content: &T,
    ) -> Response {
        let request = Request::from_parts(self.parts, Body::empty());
        let mut page = match Page::from_request(request, &()).await {
            Ok(page) => page,
            Err(refused) => return refused,
        };
        if let Some(shell) = shell {
            page.context.insert("shell", shell);
        }
        page.context.insert(name.to_string(), content);
        match page.render(template) {
            Ok(mut response) => {
                response.headers_mut().insert(
                    header::CACHE_CONTROL,
                    header::HeaderValue::from_static(CACHE),
                );
                response
            }
            Err(failure) => failure.into_response(),
        }
    }
}
