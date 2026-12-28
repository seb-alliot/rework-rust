//! An administrator opening a page of the console: what the bot and our own
//! routes answer them, and the page sent back. What they change there is `writes.rs`'s.
use std::sync::Arc;

use std::time::Duration;

use runique::{
    axum::{
        body::Body,
        extract::{FromRequest, FromRequestParts, Request},
        http::{Uri, header, request::Parts},
    },
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    serde::de::DeserializeOwned,
};

use crate::{console::Console, no_access::no_access};
use base_auth::{session::Session, signed_in::SignedIn};
use base_bot::relay::{read_from_bot, read_from_bot_or_why, send_to_bot};
use base_web::response::Failure;
use bot_administrators::Admin;
use dashboard_frame::{entrance::turned_away, track_errors};
use form_shared::ActionForm;
use tools::{
    answers::{refusal_texts, route_answers::query_in},
    forms::htmx_forms::is_from_htmx,
};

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
        // htmx would follow the redirection and put that page in the one shown.
        let by_htmx = is_from_htmx(&parts.headers);
        let SignedIn(session) = match SignedIn::from_request_parts(parts, state).await {
            Ok(signed_in) => signed_in,
            Err(refusal) if by_htmx => return Err(refusal),
            Err(refusal) => return Err(turned_away(refusal, &parts.uri)),
        };
        let Some(engine) = parts.extensions.get::<AEngine>().cloned() else {
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        };
        let admin = match Admin::from_request_parts(parts, state).await {
            Ok(admin) => admin,
            Err(refusal) if refusal.status() == StatusCode::FORBIDDEN && !by_htmx => {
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

    /// The filters of the page a form was sent from, which the answer keeps. htmx says
    /// the address the browser shows, the browser the one of the page.
    pub fn asked<T: DeserializeOwned + Default>(&self) -> Query<T> {
        let opened = ["hx-current-url", "referer"].iter().find_map(|name| {
            let address = self.parts.headers.get(*name)?.to_str().ok()?;
            address.parse::<Uri>().ok()
        });
        let query = opened.as_ref().and_then(Uri::query).unwrap_or_default();
        query_in(&format!("/?{query}")).unwrap_or_else(|_| Query(T::default()))
    }

    /// Has the bot do what only it does, at `path` of its API. The form that asks for
    /// it has `data-asks-bot` (`swapped_forms.js`).
    pub async fn send_to_bot(
        &self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Result<Value, Failure> {
        let answer = send_to_bot(&self.parts, method, path, body).await;
        answer.map_err(refusal_texts::refused_by_bot)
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
        self.show_with(template, console, name, content, |_| ())
            .await
    }

    /// The same for a page whose forms Runique draws: `add_forms` puts them in its
    /// context.
    pub async fn show_with<T: Serialize>(
        mut self,
        template: &str,
        console: &Console,
        name: &'static str,
        content: &T,
        add_forms: impl FnOnce(&mut Page),
    ) -> Response {
        // The page may answer a form, already read.
        self.parts.method = Method::GET;
        for sent in [header::CONTENT_TYPE, header::CONTENT_LENGTH] {
            self.parts.headers.remove(sent);
        }
        let request = Request::from_parts(self.parts, Body::empty());
        let mut page = match Page::from_request(request, &()).await {
            Ok(page) => page,
            Err(refused) => return refused,
        };
        page.context.insert("console", console);
        page.context.insert(name, content);
        // Of the component `action_form`, which the frame holds.
        let action_form = page.form::<ActionForm>(ActionForm::NAME);
        page.context.insert("action_form", &action_form);
        add_forms(&mut page);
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
