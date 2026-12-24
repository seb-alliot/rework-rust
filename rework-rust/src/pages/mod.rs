//! The pages written with Tera. Each one has its struct, all its template
//! (`templates/pages/`) shows: the texts come translated and the numbers
//! written. The template puts the components of `templates/components/`
//! together, each with its sheet in `static/components/`.
pub mod administration;
pub mod components;
pub mod dashboard;
pub mod evidence_file;
pub mod forms_demo;
pub mod last_server;
pub mod login;
pub mod member_space;
pub mod my_servers;
pub mod my_wrapped;
pub mod not_found;
pub mod public_pages;
pub mod public_profile;
pub mod shop;

use runique::{
    axum::extract::{FromRequest, Request},
    http::request::Request as Page,
    prelude::*,
};

/// `template` with `shown` under `name`.
async fn rendered<T: Serialize>(
    request: Request,
    template: &str,
    name: &'static str,
    shown: &T,
) -> Response {
    let mut page = match Page::from_request(request, &()).await {
        Ok(page) => page,
        Err(refused) => return refused,
    };
    page.context.insert(name, shown);
    match page.render(template) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}
