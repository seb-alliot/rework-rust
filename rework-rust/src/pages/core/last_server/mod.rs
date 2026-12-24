//! `/`: the dashboard of the server opened last. Only the browser knows which
//! one it is, so the page is a script with the servers the member may open; a
//! visitor goes on to the sign-in from there, once the session of the former
//! sign-in is moved to the new one.
mod texts;

use runique::{axum::extract::Request, prelude::*};

use crate::{
    dashboard::shared::writing::translated_texts::{Texts, texts},
    rendered,
};
use base::{
    auth::{session::Session, signed_in::SignedIn},
    common::web::response::Failure,
};
use frontend::{is_preview_crawler, serve_link_preview};
use guild_core::user::views::Reachable;

const TEMPLATE: &str = "pages/last_server.html";

/// What `pages/last_server.html` shows.
#[derive(Serialize)]
struct LastServer {
    is_signed_in: bool,
    /// The ids of the servers whose dashboard the member opens, by name.
    guilds: Vec<String>,
    text: Texts,
}

pub async fn last_server(
    Extension(engine): Extension<AEngine>,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    if is_preview_crawler(request.headers()) {
        return serve_link_preview(request).await;
    }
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
        text: texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "last", &page).await
}

async fn open_to(engine: &AEngine, session: &Session) -> Result<Vec<String>, Failure> {
    let reachable = Reachable::ask(&engine.db, session, false).await?;
    let guilds = reachable.open_guilds(&engine.db, session).await?;
    Ok(guilds.iter().map(|guild| guild.id.to_string()).collect())
}
