//! `shared_ui`, the components Kotbo's projects share, called as `<kotbo.…>` in the
//! templates (`with_tera` in `main.rs`): its files, which a page that calls them loads,
//! and `/dev/kotbo-ui`, where they are all to be seen. In production, that address
//! doesn't exist.
use runique::{
    axum::{extract::Path, http::header},
    http::request::Request as Page,
    prelude::{IntoResponse, Response, StatusCode, is_dev},
};

const TEMPLATE: &str = "pages/kotbo_ui.html";
const SCRIPT: &str = "text/javascript; charset=utf-8";

/// `GET /kotbo-ui/{file}`, whose address `kotbo_file` writes. `charts.js` needs `static/js/vendor/chart.js` before it.
pub async fn file(Path(file): Path<String>) -> Response {
    let (kind, content) = match file.as_str() {
        "kotbo.css" => ("text/css; charset=utf-8", shared_ui::CSS),
        "kotbo.js" => (SCRIPT, shared_ui::JS),
        "charts.js" => (SCRIPT, shared_ui::CHARTS_JS),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let cache = if is_dev() {
        "no-cache"
    } else {
        "public, max-age=31536000, immutable"
    };
    let headers = [(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, cache)];
    (headers, content).into_response()
}

pub async fn shared_components_page(mut page: Page) -> Response {
    if !is_dev() {
        return StatusCode::NOT_FOUND.into_response();
    }
    match page.render(TEMPLATE) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}
