//! What an address without a page shows: where to search, the way home, and how
//! to report the link that led there. A page answers 404 without a word; this
//! one is put in its place.
use runique::{
    axum::{
        body::Body,
        extract::{FromRequestParts, Request},
        handler::Handler,
        http::header,
        middleware::{Next, from_fn},
        routing::MethodRouter,
    },
    prelude::*,
};

use crate::{
    layout::{page_frame::Shell, seasonal_skin::is_winter},
    member_servers::{Servers, servers_of},
    rendered,
};
use base_auth::signed_in::SignedIn;
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

const TEMPLATE: &str = "pages/not_found.html";

const TEXTS: &[&str] = &[
    "a11y_command_palette",
    "channel_links_link_copied",
    "common_close",
    "common_copy",
    "common_delete",
    "confirm_impacts_title",
    "cp_hint_navigate",
    "cp_hint_open",
    "cp_no_result",
    "cp_search_ph",
    "d7_cancel",
    "d7_confirm",
    "d7_confirm_required",
    "d7_type_to_confirm_post",
    "d7_type_to_confirm_pre",
    "nf_back_home",
    "nf_desc",
    "nf_report_link",
    "nf_search",
    "nf_title",
    "save_failed",
];

#[derive(Serialize)]
struct NotFound {
    /// Searching and reporting need an account.
    signed_in: bool,
    is_winter: bool,
    /// The bar above, of the first server they open.
    shell: Option<Shell>,
    text: &'static Texts,
}

/// The route of a page: what it doesn't find is said by `pages/not_found.html`.
pub fn page<H, T>(handler: H) -> MethodRouter
where
    H: Handler<T, ()>,
    T: 'static,
{
    get(handler).layer(from_fn(instead_of_nothing))
}

/// Around a page: shows this one to a reader when it finds nothing. A script's
/// request keeps the bare status.
pub async fn instead_of_nothing(request: Request, next: Next) -> Response {
    let reads_pages = request
        .headers()
        .get(header::ACCEPT)
        .and_then(|accepted| accepted.to_str().ok())
        .is_some_and(|accepted| accepted.contains("text/html"));
    if !reads_pages {
        return next.run(request).await;
    }
    let (parts, body) = request.into_parts();
    let kept = parts.clone();
    let answer = next.run(Request::from_parts(parts, body)).await;
    let says_nothing = answer.status() == StatusCode::NOT_FOUND
        && !answer.headers().contains_key(header::CONTENT_TYPE);
    if says_nothing {
        not_found(Request::from_parts(kept, Body::empty())).await
    } else {
        answer
    }
}

pub async fn not_found(request: Request) -> Response {
    let (mut parts, body) = request.into_parts();
    let member = SignedIn::from_request_parts(&mut parts, &()).await.ok();
    let signed_in = member.is_some();
    let engine = parts.extensions.get::<AEngine>().cloned();
    let shell = match (member, engine) {
        (Some(SignedIn(session)), Some(engine)) => {
            match servers_of(&engine, session, None, parts.uri.path()).await {
                Ok(Servers { shell, .. }) => shell,
                Err(failure) => {
                    let status = failure.into_response().status();
                    tracing::warn!(%status, "serveurs du membre illisibles pour une page introuvable");
                    None
                }
            }
        }
        _ => None,
    };
    let page = NotFound {
        signed_in,
        is_winter: is_winter(),
        shell,
        text: kept_texts(TEXTS),
    };
    let mut answer = rendered(Request::from_parts(parts, body), TEMPLATE, "missing", &page).await;
    if answer.status().is_success() {
        *answer.status_mut() = StatusCode::NOT_FOUND;
    }
    answer
}
