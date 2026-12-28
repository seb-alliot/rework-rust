//! `/dashboard/{guild_id}/analytics`: a bar of categories, then the views of
//! the category, one shown at a time. The address carries the view
//! (`/analytics/emojis`), the period and the filters: the category comes from
//! the view, the old links keep working.
//!
//! Each view says what it follows: every filter, the period alone, or its own
//! window of time. The views are in the crates beside this one (`server_analytics_<group>`).
mod category_bar;
mod page_content;
mod routes;
mod texts;
mod website;
mod writes;

use std::pin::Pin;

use runique::{
    axum::{extract::rejection::PathRejection, http::Uri},
    http::request::Request as Page,
    prelude::*,
    serde::de::DeserializeOwned,
};

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use page_content::draw;
use server_analytics_frame::sections::MOVED_TO_PAGE;
use tools::{
    answers::route_answers::query_in, forms::htmx_forms::leaving_for, page::page_links::link_to,
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/general/server_analytics.html";

/// Its content alone.
const PART: &str = "pages/dashboard/general/_server_analytics_content.html";

/// The view opened alone, asked for once the page is there.
const VIEW: &str = "pages/dashboard/general/_server_analytics_view.html";

/// The page as the paid offers have it, filled with made-up figures.
const EXAMPLE: &str = "https://kotbo.fr/demo/analytics";

/// The end of the address, absent from the overview's.
#[derive(Deserialize)]
pub struct Address {
    #[serde(default)]
    tab: String,
}

/// What the address asks, for one of the views: each reads its own settings there.
fn read_address<T: DeserializeOwned + Default>(address: &str) -> T {
    query_in(address)
        .map(|Query(asked)| asked)
        .unwrap_or_default()
}

/// `/analytics` and `/analytics/{tab}`
pub async fn analytics(
    Extension(engine): Extension<AEngine>,
    place: Result<Path<Address>, PathRejection>,
    uri: Uri,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Ok(Path(Address { tab })) = place else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if let Some((_, page)) = MOVED_TO_PAGE.iter().find(|(old, _)| *old == tab) {
        return Ok(leaving_for(&request, &link_to(visit.guild_id(), page)));
    }
    show(&engine, &visit, request, &tab, &uri.to_string()).await
}

/// The view `tab`, as `address` asks for it: the page, or its content alone for htmx. On
/// the heap: the reads of all the views make a large future.
fn show<'a>(
    engine: &'a AEngine,
    visit: &'a Visit,
    request: Page,
    tab: &'a str,
    address: &'a str,
) -> Pin<Box<dyn Future<Output = Result<Response, Failure>> + Send + 'a>> {
    Box::pin(draw(engine, visit, request, tab, address))
}
