//! A member opening a page of a server: who they are, what the bot answers them,
//! and the page sent back.
use std::time::Duration;

use chrono_tz::Tz;
use runique::{
    axum::{
        body::Body,
        extract::{FromRequest, FromRequestParts, Request},
        http::{Method, header, request::Parts},
    },
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    serde::de::DeserializeOwned,
    translation::current_lang,
};

use crate::{
    entrance::turned_away,
    layout::{bot_state::BotState, page_frame::Shell},
};
use base_bot::relay::{Refusal, read_from_bot, read_from_bot_or_why, send_to_bot};
use base_database::db::read_column;
use entities_servers::guild;
use form_shared::ActionForm;
use guild_core::access::{InGuild, Own};
use tools::{answers::refusal_texts, forms::htmx_forms::is_from_htmx};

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
    engine: AEngine,
    parts: Parts,
}

/// The same for a form some members may send without the right to change the
/// settings (`access::Own`): its handler checks what they may write.
pub struct OwnVisit(pub Visit);

impl<S: Send + Sync> FromRequestParts<S> for Visit {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        let member = InGuild::from_request_parts(parts, state).await;
        Self::of(member, parts)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for OwnVisit {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        let member = Own::from_request_parts(parts, state).await;
        Visit::of(member.map(|Own(member)| member), parts).map(Self)
    }
}

impl Visit {
    fn of(
        member: std::result::Result<InGuild, Response>,
        parts: &Parts,
    ) -> std::result::Result<Self, Response> {
        let member = member.map_err(|refusal| {
            // htmx would follow the redirection and put that page in the form.
            if is_from_htmx(&parts.headers) {
                refusal
            } else {
                turned_away(refusal, &parts.uri)
            }
        })?;
        let Some(engine) = parts.extensions.get::<AEngine>().cloned() else {
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        };
        let mut parts = parts.clone();
        // The bot answers in the language of the page, not in that of the browser.
        if let Ok(language) = header::HeaderValue::from_str(current_lang().code()) {
            parts.headers.insert(header::ACCEPT_LANGUAGE, language);
        }
        Ok(Self {
            member,
            engine,
            parts,
        })
    }

    pub fn guild_id(&self) -> &str {
        &self.member.guild_id
    }

    /// What our routes take first, for the pages that call one
    /// (`route_answers.rs`).
    pub fn engine(&self) -> Extension<AEngine> {
        Extension(self.engine.clone())
    }

    /// The request a route hands over to the bot when it can't answer itself, to
    /// `path` of the server's API.
    pub fn request_to(&self, path: &str) -> Request {
        let mut parts = self.parts.clone();
        parts.method = Method::GET;
        let address = format!("/api/dashboard/guilds/{}{path}", self.guild_id());
        if let Ok(address) = address.parse() {
            parts.uri = address;
        }
        // Read here, not by the browser: neither compressed nor "not modified".
        // What the member wrote stays here.
        for name in [
            header::ACCEPT_ENCODING,
            header::IF_NONE_MATCH,
            header::IF_MODIFIED_SINCE,
            header::CONTENT_LENGTH,
            header::CONTENT_TYPE,
            header::TRANSFER_ENCODING,
        ] {
            parts.headers.remove(name);
        }
        Request::from_parts(parts, Body::empty())
    }

    /// The same for a route that writes what it reads in the `body`.
    pub fn request_with(&self, method: Method, path: &str, body: &Value) -> Request {
        let mut request = self.request_to(path);
        *request.method_mut() = method;
        let json = header::HeaderValue::from_static("application/json");
        request.headers_mut().insert(header::CONTENT_TYPE, json);
        *request.body_mut() = Body::from(body.to_string());
        request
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

    /// Has the bot do what only it does, at `path` of the server's API. The form
    /// that asks for it has `data-asks-bot` (`swapped_forms.js`).
    pub async fn send_to_bot(
        &self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Result<Value, Refusal> {
        let path = format!("/api/dashboard/guilds/{}{path}", self.guild_id());
        self.send_to_bot_at(method, &path, body).await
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
        let path = format!("/api/dashboard/guilds/{guild_id}{path}");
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
        let path = format!("/api/dashboard/guilds/{}{path}", self.guild_id());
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
        match Page::from_request(request, &()).await {
            Ok(page) => render_page(page, template, shell, name, content),
            Err(refused) => refused,
        }
    }
}

/// `Visit::show` for a handler that took the `request` itself, as one with a
/// Runique form does; without `shell`, `Visit::show_part`.
pub fn render_page<T: Serialize>(
    mut request: Page,
    template: &str,
    shell: Option<&Shell>,
    name: &str,
    content: &T,
) -> Response {
    if let Some(shell) = shell {
        request.context.insert("shell", shell);
        request.context.insert("bot_state", &BotState::known());
    }
    request.context.insert(name.to_string(), content);
    // Of the component `action_form`, which any page may hold.
    let action_form = request.form::<ActionForm>(ActionForm::NAME);
    request.context.insert("action_form", &action_form);
    match request.render(template) {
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
