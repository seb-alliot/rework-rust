//! What a browser opens outside `/api`: the built dashboard, and the pages the
//! bot writes itself. Served after every route and outside the middlewares,
//! like Runique's static files: these pages carry their own security policy,
//! which Runique's would replace.
mod files;
mod from_bot;
mod robots;

pub use self::robots::robots_txt;

use runique::axum::{
    Router,
    extract::Request,
    http::{Method, StatusCode},
    response::{IntoResponse, Response},
};

/// Adds them to the built application's `router`, behind its routes.
pub fn serve(router: Router) -> Router {
    files::warn_if_not_built();
    router.fallback(serve_browser_request)
}

async fn serve_browser_request(request: Request) -> Response {
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Some(target) = from_bot::bot_path_of(request.uri()) {
        return from_bot::serve_bot_page(request, &target).await;
    }
    if !files::is_client_route(request.uri().path()) {
        return files::serve_file(request).await;
    }
    if from_bot::is_preview_crawler(request.headers()) {
        return from_bot::serve_link_preview(request).await;
    }
    files::serve_dashboard_page(request).await
}
