//! `/login`: the way in, through Discord. Whoever has a session goes on to
//! `/`. The script asks `/api/config` whether the sign-in is set up before it
//! leaves for Discord, and says why it can't otherwise.
pub mod sign_out;
mod texts;

use runique::chrono::Datelike;
use runique::{
    axum::{extract::Request, response::Redirect},
    prelude::*,
};

use crate::rendered;
use base_auth::signed_in::SignedIn;
use frontend::link_preview;
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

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
    said: &'static Texts,
    text: &'static Texts,
}

pub async fn login(member: Result<SignedIn, Response>, request: Request) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    if member.is_ok() {
        return Redirect::to("/").into_response();
    }
    let page = LoginPage {
        year: Utc::now().year(),
        said: kept_texts(SAID),
        text: kept_texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "login", &page).await
}
