//! The member who asks for a section of their space, or changes something in it. The
//! page asks for each section once it is there, apart: one that can't be read leaves the
//! others usable.
use std::sync::Arc;

use runique::chrono_tz::Tz;
use runique::{
    axum::http::{Method, Uri, request::Parts},
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::PATH;
use base_auth::{session::Session, signed_in::SignedIn};
use base_bot::relay::{Refusal, send_to_bot};
use base_web::response::Failure;
use dashboard_frame::entrance::turned_away;
use tools::{
    forms::htmx_forms::{is_from_htmx, refused, telling_in_page},
    writing::translated_texts::text,
};

/// Where the server writes the dates, until the browser does.
pub const ZONE: Tz = Tz::Europe__Paris;

pub struct Member {
    pub session: Arc<Session>,
    /// What the bot needs to know them, for what it still does.
    parts: Parts,
}

impl<S: Send + Sync> FromRequestParts<S> for Member {
    type Rejection = Response;

    /// A section is no page of its own: opened by the browser, the whole space is shown.
    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        let member = SignedIn::from_request_parts(parts, state).await;
        let is_part = is_from_htmx(&parts.headers);
        match member {
            Err(refusal) if is_part => Err(refusal),
            Err(refusal) => Err(turned_away(refusal, &Uri::from_static(PATH))),
            Ok(_) if !is_part && parts.method == Method::GET => {
                Err(Redirect::to(PATH).into_response())
            }
            Ok(SignedIn(session)) => Ok(Self {
                session,
                parts: parts.clone(),
            }),
        }
    }
}

impl Member {
    pub fn signed_in(&self) -> SignedIn {
        SignedIn(self.session.clone())
    }

    /// Has the bot do what only it does.
    pub async fn send_to_bot(
        &self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Result<Value, Refusal> {
        send_to_bot(&self.parts, method, path, body).await
    }
}

/// `{name}` of the address, as an address of the page writes it.
pub fn part_of_address(request: &Page, name: &str) -> String {
    runique::urlencoding::encode(request.get_path(name).unwrap_or_default()).into_owned()
}

/// What failed, in the words of the page whatever the route said.
pub fn failed(status: StatusCode, name: &str) -> Failure {
    Failure::refused(status, &text(name))
}

/// What `draw` shows of a change once it is made, which the line at the bottom of the
/// page says as the text `said`; or why it was refused.
pub async fn answer<T>(
    request: Page,
    written: Result<T, Failure>,
    said: &str,
    draw: impl FnOnce(Page, T) -> Response,
) -> Response {
    let written = match written {
        Ok(written) => written,
        Err(failure) => return refused(&request, failure, PATH).await,
    };
    if !is_from_htmx(&request.headers) {
        return Redirect::to(PATH).into_response();
    }
    telling_in_page(draw(request, written), &text(said), &[])
}

/// A section with nothing to show: it stays hidden.
pub fn nothing() -> Response {
    StatusCode::NO_CONTENT.into_response()
}
