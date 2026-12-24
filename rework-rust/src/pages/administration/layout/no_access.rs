//! What an address of the console shows whoever doesn't administer the bot:
//! there is nowhere to send them, so the page says it.
use std::sync::Arc;

use runique::{
    axum::{body::Body, extract::Request, http::request::Parts},
    prelude::*,
};

use base::auth::session::Session;
use pages_core::{
    dashboard::{
        layout::page_frame::Shell,
        shared::writing::translated_texts::{Texts, text, texts},
    },
    member_servers::{Servers, servers_of},
    rendered,
};

const TEMPLATE: &str = "pages/administration/no_access.html";

const TEXTS: &[&str] = &[
    "channel_links_link_copied",
    "common_close",
    "common_copy",
    "common_delete",
    "common_retry",
    "confirm_impacts_title",
    "d7_add_to_server",
    "d7_cancel",
    "d7_confirm",
    "d7_confirm_required",
    "d7_type_to_confirm_post",
    "d7_type_to_confirm_pre",
    "navbar_logout",
    "save_failed",
];

#[derive(Serialize)]
struct NoAccess {
    title: String,
    about: String,
    /// They open no server either: what helps is to add the bot to one.
    adds_server: bool,
    /// The bar above, of the first server they open.
    shell: Option<Shell>,
    text: Texts,
}

pub async fn no_access(engine: &AEngine, session: Arc<Session>, parts: &Parts) -> Response {
    let path = parts.uri.path();
    let (adds_server, shell) = match servers_of(engine, session, None, path).await {
        Ok(Servers { open, shell }) => (open.is_empty(), shell),
        // Discord doesn't answer: nothing tells whether they have a server.
        Err(failure) => {
            let status = failure.into_response().status();
            tracing::warn!(%status, "serveurs du membre illisibles pour un refus");
            (false, None)
        }
    };
    let (title, about) = if adds_server {
        ("no_guild_access_title", "no_guild_access_desc")
    } else {
        ("no_feature_access_title", "no_feature_access_desc")
    };
    let page = NoAccess {
        title: text(title),
        about: text(about),
        adds_server,
        shell,
        text: texts(TEXTS),
    };
    let request = Request::from_parts(parts.clone(), Body::empty());
    let mut answer = rendered(request, TEMPLATE, "refused", &page).await;
    if answer.status().is_success() {
        *answer.status_mut() = StatusCode::FORBIDDEN;
    }
    answer
}
