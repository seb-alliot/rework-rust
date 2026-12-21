//! What a browser opens outside `/api`: the built dashboard, and the pages the
//! bot writes itself. Routes of their own, so Runique's middlewares give the
//! dashboard its CSRF token and its nonce. The bot's pages keep the security
//! policy the bot gives them.
mod boot;
mod files;
mod from_bot;
mod outside_images;
mod robots;

use runique::axum::{
    extract::Request,
    http::{Method, StatusCode},
    response::{IntoResponse, Response},
};

pub use self::{
    files::{dashboard_dist, warn_if_not_built},
    from_bot::{is_preview_crawler, serve_link_preview},
    outside_images::allow_outside_images,
    robots::robots_txt,
};

/// `/` and `/{*path}`: the routes before them answer first.
pub async fn serve_browser_request(request: Request) -> Response {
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
