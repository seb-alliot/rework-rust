//! `/`, and `/billing` as the bot writes it in its messages: the page of the server opened
//! last. Only the browser knows which
//! one it is, so the page is a script with the servers the member may open; a
//! visitor goes on to the sign-in from there, once the session of the former
//! sign-in is moved to the new one.
mod texts;

use runique::{
    axum::{
        extract::{FromRequestParts, Request},
        http::Uri,
    },
    prelude::*,
};

use crate::{old_addresses::is_former, rendered};
use base_auth::{session::Session, signed_in::SignedIn};
use base_web::response::Failure;
use frontend::{is_file, link_preview, serve_file};
use guild_core::user::views::Reachable;
use tools::{
    page::page_links::is_without_server,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

const TEMPLATE: &str = "pages/last_server.html";

/// What `pages/last_server.html` shows.
#[derive(Serialize)]
struct LastServer {
    is_signed_in: bool,
    /// The ids of the servers whose dashboard the member opens, by name.
    guilds: Vec<String>,
    text: &'static Texts,
}

pub async fn last_server(
    Extension(engine): Extension<AEngine>,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    let session = match member {
        Ok(SignedIn(session)) => Some(session),
        Err(refusal) if refusal.status() == StatusCode::UNAUTHORIZED => None,
        Err(failure) => return failure,
    };
    let guilds = match &session {
        // Without their servers, a member still has their own space.
        Some(session) => open_to(&engine, session).await.unwrap_or_else(|failure| {
            let status = failure.into_response().status();
            tracing::warn!(%status, "serveurs du membre illisibles");
            Vec::new()
        }),
        None => Vec::new(),
    };
    let page = LastServer {
        is_signed_in: session.is_some(),
        guilds,
        text: kept_texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "last", &page).await
}

/// What no route answers: a page of a server without its server, a public file, or
/// nothing: `not_found::page`, around it, then says so.
pub async fn unanswered(request: Request) -> Response {
    let path = request.uri().path();
    if is_file(path) {
        return serve_file(request).await;
    }
    if let Some(address) = without_last_slash(request.uri()) {
        return Redirect::permanent(&address).into_response();
    }
    if is_without_server(path) || is_former(path) {
        return of_last_server(request).await;
    }
    match link_preview(request).await {
        Ok(preview) => preview,
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// `/servers` for `/servers/`, as the former dashboard took it. Not for `//…`, which
/// names another site.
fn without_last_slash(uri: &Uri) -> Option<String> {
    let page = uri.path().strip_suffix('/')?;
    if page.is_empty() || page.starts_with("//") || page.ends_with('/') {
        return None;
    }
    let query = uri.query().map(|query| format!("?{query}"));
    Some(format!("{page}{}", query.unwrap_or_default()))
}

/// The page asked for, of the server opened last.
pub async fn of_last_server(request: Request) -> Response {
    let (mut parts, body) = request.into_parts();
    let engine = match Extension::<AEngine>::from_request_parts(&mut parts, &()).await {
        Ok(engine) => engine,
        Err(missing) => return missing.into_response(),
    };
    let member = SignedIn::from_request_parts(&mut parts, &()).await;
    last_server(engine, member, Request::from_parts(parts, body)).await
}

async fn open_to(engine: &AEngine, session: &Session) -> Result<Vec<String>, Failure> {
    let reachable = Reachable::ask(&engine.db, session, false).await?;
    let guilds = reachable.open_guilds(&engine.db, session).await?;
    Ok(guilds.iter().map(|guild| guild.id.to_string()).collect())
}
