//! `POST /sign-out`: the way out, from any page. Its form is the component
//! `sign_out_form`. Runique's token is enough: nothing else is asked of who leaves.
use runique::{http::request::Request as Page, prelude::*};

use base_auth::session::close_session;
use base_web::{request::is_own_path, response::Failure};
use tools::forms::htmx_forms::{check_token, refused, sent_field};

/// The page shown to who is signed out.
const AFTER: &str = "/login";

/// Where a member goes whose session stays open, told why: the page of the sign-in
/// would have them believe it is closed.
const STILL_IN: &str = "/servers";

pub async fn sign_out(Extension(engine): Extension<AEngine>, request: Page) -> Response {
    if let Err(refusal) = check_token(&request) {
        return refused(&request, refusal, STILL_IN).await;
    }
    if let Err(error) = close_session(&engine, &request.session).await {
        tracing::warn!(%error, "session impossible à fermer");
        let refusal = Failure::because(StatusCode::SERVICE_UNAVAILABLE, "api.sessions_unavailable");
        return refused(&request, refusal, STILL_IN).await;
    }
    let back = sent_field(&request, "back");
    Redirect::to(if is_own_path(back) { back } else { AFTER }).into_response()
}
