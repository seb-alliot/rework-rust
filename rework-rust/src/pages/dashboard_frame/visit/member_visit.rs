//! A member opening a page of a server: who they are, what the bot answers them,
//! and the page sent back.
use runique::chrono_tz::Tz;
use runique::{
    axum::{
        body::Body,
        extract::{FromRequest, FromRequestParts, Request},
        http::{HeaderMap, Method, header, request::Parts},
    },
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    translation::current_lang,
};

use crate::{
    entrance::turned_away,
    layout::{bot_state::BotState, page_frame::Shell},
    track_errors,
};
use base_database::db::read_column;
use entities_servers::guild;
use form_shared::ActionForm;
use guild_core::access::{BeingSetUp, InGuild, Own};
use tools::{forms::htmx_forms::is_from_htmx, page::page_links::link_to};

/// A page holds its member's data and their CSRF token.
const CACHE: &str = "private, no-store";
const DEFAULT_TIMEZONE: Tz = Tz::Europe__Paris;
/// The setup of a server, the only page of one that isn't set up yet.
const SETUP: &str = "/onboarding";

/// Whoever can't open the page is sent elsewhere by the extractor.
pub struct Visit {
    pub member: InGuild,
    engine: AEngine,
    pub(super) parts: Parts,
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
        if let Some(to_setup) = sent_to_setup(&member.guild_id, parts) {
            return Err(to_setup);
        }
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

    /// Whether the server is still in its setup, the only page it then has.
    pub fn is_being_set_up(&self) -> bool {
        self.parts.extensions.get::<BeingSetUp>().is_some()
    }

    pub fn guild_id(&self) -> &str {
        &self.member.guild_id
    }

    pub fn headers(&self) -> &HeaderMap {
        &self.parts.headers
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
        if let Ok(address) = self.own_api(path).parse() {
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

/// The way to the setup from any other page of a server that isn't set up yet. What is
/// written goes through: the setup sends some of its forms to the other pages.
fn sent_to_setup(guild_id: &str, parts: &Parts) -> Option<Response> {
    parts.extensions.get::<BeingSetUp>()?;
    let setup = link_to(guild_id, SETUP);
    let is_read = matches!(parts.method, Method::GET | Method::HEAD);
    if !is_read || parts.uri.path() == setup {
        return None;
    }
    // htmx would put the setup in the part it asked for.
    Some(if is_from_htmx(&parts.headers) {
        (StatusCode::NO_CONTENT, [("hx-redirect", setup)]).into_response()
    } else {
        Redirect::to(&setup).into_response()
    })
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
        track_errors(&mut request);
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
