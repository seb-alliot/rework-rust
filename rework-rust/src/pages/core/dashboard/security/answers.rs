//! What the pages of this section answer to what is written from them, with
//! `shared::forms::htmx_forms`.
use runique::{http::request::Request as Page, prelude::*, success};

pub use crate::dashboard::shared::forms::htmx_forms::{check_action, check_token};
use crate::dashboard::shared::{answers::refusal_texts, writing::translated_texts::text};
use base::{bot::relay::Refusal, common::web::response::Failure};

/// Opens `page` again for a browser without htmx, which says there the text
/// `said`, if any.
pub async fn show_page_again(request: &Page, said: Option<&str>, page: &str) -> Response {
    if let Some(said) = said {
        success!(request.notices => text(said));
    }
    Redirect::to(page).into_response()
}

/// What the bot refused, in its own words.
pub fn from_bot(refusal: Refusal) -> Failure {
    let status = refusal.status;
    Failure::refused(status, &refusal_texts::refusal_text(refusal))
}

/// The form `name` of the page as it opens, whatever was sent.
pub fn blank<F: RuniqueForm>(request: &Page, name: &'static str) -> F {
    let mut form = request.form::<F>(name);
    form.clear();
    form
}

/// `fragment`, put by htmx in place of `target` instead of the part its form
/// names.
pub fn in_place_of(target: &'static str, mut fragment: Response) -> Response {
    let headers = fragment.headers_mut();
    headers.insert("hx-retarget", HeaderValue::from_static(target));
    headers.insert("hx-reswap", HeaderValue::from_static("outerHTML show:none"));
    fragment
}
