//! `/form/{form_id}`: a recruitment form or a custom one, filled in by anyone
//! who has its link. Its script reads the form at `/api/public/forms/{id}` and
//! sends the answers.
mod texts;

use runique::{axum::extract::Request, prelude::*};

use super::{Visitor, is_plain, rendered};
use base::auth::signed_in::SignedIn;
use frontend::{is_preview_crawler, serve_link_preview};
use pages_core::dashboard::shared::writing::translated_texts::{Texts, texts};

const TEMPLATE: &str = "pages/public_form.html";

/// What the script says.
const SAID: &[&str] = &[
    "pfm_auth_continue",
    "pfm_auth_submit",
    "pfm_email_ph",
    "pfm_form",
    "pfm_invalid_email",
    "pfm_max",
    "pfm_min",
    "pfm_network",
    "pfm_next",
    "pfm_required",
    "pfm_select",
    "pfm_send_failed",
    "pfm_sending",
    "pfm_sent_desc",
    "pfm_submit",
];

#[derive(Deserialize)]
pub struct InPath {
    form_id: String,
}

/// What `pages/public_form.html` shows.
#[derive(Serialize)]
struct FormPage {
    form_id: String,
    visitor: Option<Visitor>,
    sign_in: String,
    said: Texts,
    text: Texts,
}

pub async fn public_form(
    Path(InPath { form_id }): Path<InPath>,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    if is_preview_crawler(request.headers()) {
        return serve_link_preview(request).await;
    }
    if !is_plain(&form_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let shown = FormPage {
        sign_in: format!("/api/auth/discord/login?returnTo=/form/{form_id}"),
        form_id,
        visitor: member.ok().map(|SignedIn(session)| Visitor::of(&session)),
        said: texts(SAID),
        text: texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "form", &shown).await
}
