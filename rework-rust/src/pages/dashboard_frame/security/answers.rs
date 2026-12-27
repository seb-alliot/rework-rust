//! What the pages of this section answer to what is written from them, with
//! `tools::forms::htmx_forms`.
use runique::{http::request::Request as Page, prelude::*, success};

/// What the bot refused, in its own words.
pub use tools::answers::refusal_texts::refused_by_bot as from_bot;
pub use tools::forms::{
    htmx_forms::{check_action, check_token},
    htmx_places::in_place_of,
};
use tools::writing::translated_texts::text;

/// Opens `page` again for a browser without htmx, which says there the text
/// `said`, if any.
pub async fn show_page_again(request: &Page, said: Option<&str>, page: &str) -> Response {
    if let Some(said) = said {
        success!(request.notices => text(said));
    }
    Redirect::to(page).into_response()
}

/// The form `name` of the page as it opens, whatever was sent.
pub fn blank<F: RuniqueForm>(request: &Page, name: &'static str) -> F {
    let mut form = request.form::<F>(name);
    form.clear();
    form
}
