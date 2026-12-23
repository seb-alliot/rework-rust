//! `/login`: the way in, through Discord. Whoever has a session goes on to
//! `/`. The script asks `/api/config` whether the sign-in is set up before it
//! leaves for Discord, and says why it can't otherwise.
mod texts;

use chrono::Datelike;
use runique::{
    axum::{extract::Request, response::Redirect},
    prelude::*,
};

use crate::{
    auth::signed_in::SignedIn,
    frontend::{is_preview_crawler, serve_link_preview},
    pages::{
        dashboard::shared::translated_texts::{Texts, texts},
        rendered,
    },
};

const TEMPLATE: &str = "pages/login.html";

/// Why the sign-in failed, told by the script.
const SAID: &[&str] = &[
    "login_api_config_invalid",
    "login_api_unreachable",
    "login_auth_failed",
    "login_no_code",
    "login_oauth_invalid",
    "login_unexpected_error",
];

/// What `pages/login.html` shows.
#[derive(Serialize)]
struct LoginPage {
    year: i32,
    said: Texts,
    text: Texts,
}

pub async fn login(member: Result<SignedIn, Response>, request: Request) -> Response {
    if is_preview_crawler(request.headers()) {
        return serve_link_preview(request).await;
    }
    if member.is_ok() {
        return Redirect::to("/").into_response();
    }
    let page = LoginPage {
        year: Utc::now().year(),
        said: texts(SAID),
        text: texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "login", &page).await
}
