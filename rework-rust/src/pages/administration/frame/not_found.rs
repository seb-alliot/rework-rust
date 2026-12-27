//! The addresses of the console without a page of their own: the ones that
//! moved, and the page that says there is nothing there, inside the console.
use runique::{axum::http::Uri, prelude::*};

use crate::{console::Console, visit::Visit};
use dashboard_frame::layout::seasonal_skin::is_winter;
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

const TEMPLATE: &str = "pages/administration/not_found.html";

const TEXTS: &[&str] = &[
    "nf_back_home",
    "nf_desc",
    "nf_report_link",
    "nf_search",
    "nf_title",
];

/// What `pages/administration/not_found.html` shows.
#[derive(Serialize)]
struct NotFound {
    is_winter: bool,
    text: &'static Texts,
}

/// `/admin/modules`, now a view of the statistics. Only for an administrator:
/// `Visit` turns the others away.
pub async fn former_modules(_: Visit) -> Redirect {
    Redirect::to("/admin/analytics/modules")
}

/// `/admin/` and every address no other route of the console answers. A page
/// opens with a slash after its address too, as in the Svelte dashboard.
pub async fn not_found(uri: Uri, visit: Visit) -> Response {
    let path = uri.path();
    if path.ends_with('/') {
        let page = path.trim_end_matches('/');
        let asked = uri.query().map(|query| format!("?{query}"));
        return Redirect::to(&format!("{page}{}", asked.unwrap_or_default())).into_response();
    }
    let console = Console::around(&visit.session, path);
    let page = NotFound {
        is_winter: is_winter(),
        text: kept_texts(TEXTS),
    };
    let mut answer = visit.show(TEMPLATE, &console, "missing", &page).await;
    if answer.status().is_success() {
        *answer.status_mut() = StatusCode::NOT_FOUND;
    }
    answer
}
