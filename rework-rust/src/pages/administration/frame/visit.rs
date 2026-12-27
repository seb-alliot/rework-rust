//! An administrator opening a page of the console: what the bot and our own
//! routes answer them, and the page sent back.
use std::sync::Arc;

use std::time::Duration;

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

use crate::{console::Console, no_access::no_access};
use base_auth::{session::Session, signed_in::SignedIn};
use base_bot::relay::{read_from_bot, read_from_bot_or_why};
use bot_administrators::Admin;
use dashboard_frame::{entrance::turned_away, track_errors};
use tools::answers::refusal_texts;

/// A page holds what only an administrator may read, and their CSRF token.
const CACHE: &str = "private, no-store";
/// What the bot is slower to answer is shown as unavailable.
const PATIENCE: Duration = Duration::from_secs(4);
/// For what a page has nothing to show without.
const LONG_PATIENCE: Duration = Duration::from_secs(30);

/// A visitor signs in first; who doesn't administer the bot is told so.
pub struct Visit {
    pub session: Arc<Session>,
    admin: Admin,
    engine: AEngine,
    parts: Parts,
}

impl<S: Send + Sync> FromRequestParts<S> for Visit {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        let SignedIn(session) = SignedIn::from_request_parts(parts, state)
            .await
            .map_err(|refusal| turned_away(refusal, &parts.uri))?;
        let Some(engine) = parts.extensions.get::<AEngine>().cloned() else {
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        };
        let admin = match Admin::from_request_parts(parts, state).await {
            Ok(admin) => admin,
            Err(refusal) if refusal.status() == StatusCode::FORBIDDEN => {
                return Err(no_access(&engine, session, parts).await);
            }
            Err(refusal) => return Err(refusal),
        };
        Ok(Self {
            session,
            admin,
            engine,
            parts: parts.clone(),
        })
    }
}

impl Visit {
    /// What our routes take first.
    pub fn engine(&self) -> Extension<AEngine> {
        Extension(self.engine.clone())
    }

    /// What our routes of `/api/admin` take next.
    pub fn admin(&self) -> Admin {
        self.admin.clone()
    }

    pub fn signed_in(&self) -> SignedIn {
        SignedIn(self.session.clone())
    }

    /// What the bot answers at `path`; `None` when it refuses, fails or takes
    /// too long: the page shows without it.
    pub async fn ask_bot<T: DeserializeOwned>(&self, path: &str) -> Option<T> {
        match tokio::time::timeout(PATIENCE, read_from_bot(&self.parts, path)).await {
            Ok(Ok(answer)) => Some(answer),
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

    /// The same for what the page is about, which it waits for: the error is
    /// what to say instead.
    pub async fn ask_bot_or_say<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        let answer = read_from_bot_or_why(&self.parts, path);
        match tokio::time::timeout(LONG_PATIENCE, answer).await {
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

    /// The page `template`, which reads its content under `name`.
    pub async fn show<T: Serialize>(
        self,
        template: &str,
        console: &Console,
        name: &'static str,
        content: &T,
    ) -> Response {
        let request = Request::from_parts(self.parts, Body::empty());
        let mut page = match Page::from_request(request, &()).await {
            Ok(page) => page,
            Err(refused) => return refused,
        };
        page.context.insert("console", console);
        page.context.insert(name, content);
        track_errors(&mut page);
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
