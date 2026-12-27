//! Where Kotbo's API is reached from outside.
use std::sync::LazyLock;

use reqwest::Url;

use base_settings::{SETTINGS, text};

const LOCAL_API: &str = "http://localhost:8787";

static API: LazyLock<String> = LazyLock::new(|| {
    Url::parse(&SETTINGS.discord_redirect_uri).map_or_else(
        |_| {
            let set = text("VITE_API_URL").unwrap_or_else(|| LOCAL_API.to_string());
            set.strip_suffix('/').unwrap_or(&set).to_string()
        },
        |url| url.origin().ascii_serialization(),
    )
});

/// Without a `/` at the end. The address Discord sends back to after a sign-in
/// tells it.
pub fn api_url() -> String {
    API.clone()
}
