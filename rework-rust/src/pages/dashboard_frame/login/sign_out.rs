//! `POST /sign-out`: the way out, from any page. Its form is the component
//! `sign_out_form`.
use runique::{http::request::Request as Page, prelude::*};

use base_auth::views::logout;
use tools::forms::htmx_forms::{check_action, sent_field};

/// Refused or not, this page tells where the member stands.
const AFTER: &str = "/login";

pub async fn sign_out(Extension(engine): Extension<AEngine>, request: Page) -> Response {
    let back = sent_field(&request, "back");
    // Another site would be named with its own start; browsers drop tabs and line ends.
    let is_odd = |letter: char| letter == '\\' || letter.is_control();
    let is_ours = back.starts_with('/') && !back.starts_with("//") && !back.contains(is_odd);
    let answer = Redirect::to(if is_ours { back } else { AFTER }).into_response();
    if check_action(&request).await.is_err() {
        return answer;
    }
    let (browser, headers) = (request.session.clone(), request.headers.clone());
    if let Err(error) = logout(Extension(engine), browser, headers).await {
        tracing::warn!(%error, "session impossible à fermer");
    }
    answer
}
