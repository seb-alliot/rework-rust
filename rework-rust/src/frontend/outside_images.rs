//! Lets a page show images from other sites, such as Discord's avatars.
use runique::axum::{
    http::{HeaderName, HeaderValue},
    response::Response,
};

const EMBEDDER_POLICY: HeaderName = HeaderName::from_static("cross-origin-embedder-policy");

/// Runique's `require-corp` blocks an image whose site doesn't say it can be
/// embedded, unless its tag has `crossorigin`: the Svelte pages have none.
/// `credentialless` loads it without cookies, and keeps the page isolated.
pub async fn allow_outside_images(mut response: Response) -> Response {
    if let Some(policy) = response.headers_mut().get_mut(EMBEDDER_POLICY) {
        *policy = HeaderValue::from_static("credentialless");
    }
    response
}
