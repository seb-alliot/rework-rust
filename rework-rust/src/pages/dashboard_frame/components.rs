//! `/dev/components`: every component of `templates/components/` on one page,
//! to look at them while working. In production, the address doesn't exist.
use runique::{
    http::request::Request as Page,
    prelude::{IntoResponse, Response, StatusCode, is_dev},
};

const TEMPLATE: &str = "pages/components.html";

pub async fn components_page(mut page: Page) -> Response {
    if !is_dev() {
        return StatusCode::NOT_FOUND.into_response();
    }
    match page.render(TEMPLATE) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}
