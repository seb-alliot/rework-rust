//! `POST /sign-out`: the way out, from any page. Its form is the component
//! `sign_out_form`.
use runique::{http::request::Request as Page, prelude::*};

use base_auth::session::close_session;
use base_web::request::is_own_path;
use tools::forms::htmx_forms::{check_action, sent_field};

/// Refused or not, this page tells where the member stands.
const AFTER: &str = "/login";

pub async fn sign_out(Extension(engine): Extension<AEngine>, request: Page) -> Response {
    let back = sent_field(&request, "back");
    let answer = Redirect::to(if is_own_path(back) { back } else { AFTER }).into_response();
    if check_action(&request).await.is_err() {
        return answer;
    }
    if let Err(error) = close_session(&engine, &request.session).await {
        tracing::warn!(%error, "session impossible à fermer");
    }
    answer
}
