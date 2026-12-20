//! `/robots.txt`: the one the bot wrote for the websites (`robotsTxt` in
//! `sitePages.ts`), on the dashboard's domain.
use runique::{axum::http::header, prelude::*};

use crate::settings::SETTINGS;

static ROBOTS: LazyLock<String> = LazyLock::new(|| {
    format!(
        "User-agent: *\nAllow: /\nDisallow: /s/*/preview/\nDisallow: /s/*/me\nDisallow: /cdn-cgi/\n\nSitemap: {}/s/sitemap.xml\n",
        SETTINGS.dashboard_url
    )
});

pub async fn robots_txt() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        ROBOTS.as_str(),
    )
        .into_response()
}
