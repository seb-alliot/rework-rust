//! The pages written with Tera. Each one has its struct, all its template
//! (`templates/pages/`) shows: the texts come translated and the numbers
//! written. The template puts the components of `templates/components/`
//! together, each with its sheet in `static/components/`.
//!
//! This crate is the frame of the dashboard: its menu, the visit of a member, and
//! the pages around those of a server, which are grouped as in its menu. What a page
//! needs without a visit is in `tools`, what it reads of a module in `module_answers`.
pub mod communication;
pub mod community;
pub mod components;
pub mod economy;
pub mod entrance;
pub mod evidence_file;
pub mod feedback;
pub mod general;
pub mod integrations;
pub mod last_server;
// Its bar is over the member's space too.
pub mod layout;
pub mod login;
pub mod member_servers;
pub mod moderation;
pub mod my_servers;
pub mod not_found;
pub mod old_addresses;
pub mod people;
mod routes;
pub mod security;
pub mod shared_components;
pub mod staff;
pub mod visit;

pub use routes::routes;

use base_settings::SETTINGS;
use runique::{
    axum::extract::{FromRequest, Request},
    http::request::Request as Page,
    prelude::*,
};

/// What `includes/error_tracking.html` of every layout reads, when Sentry is set.
pub fn track_errors(page: &mut Page) {
    if let Some(tracking) = &SETTINGS.error_tracking {
        page.context.insert("error_tracking", tracking);
    }
}

/// `template` with `shown` under `name`.
pub async fn rendered<T: Serialize>(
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
    track_errors(&mut page);
    match page.render(template) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}
