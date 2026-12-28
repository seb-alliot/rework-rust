//! Where the browser tells Sentry of what fails, under the names the Svelte dashboard
//! was built with. Nothing is loaded without a DSN.
use runique::prelude::Serialize;

use super::{origin_of, text};

const USUAL_ENVIRONMENT: &str = "development";
/// The share of the traces kept.
const USUAL_RATE: f64 = 0.1;

/// Read by `static/js/shared/tracking/error_tracking.js`.
#[derive(Serialize)]
pub struct ErrorTracking {
    /// Public: every browser holds it.
    pub dsn: String,
    pub environment: String,
    pub release: Option<String>,
    pub traces_sample_rate: f64,
}

impl ErrorTracking {
    pub(super) fn from_env() -> Option<Self> {
        Some(Self {
            dsn: text("VITE_SENTRY_DSN")?,
            environment: text("VITE_SENTRY_ENVIRONMENT")
                .unwrap_or_else(|| USUAL_ENVIRONMENT.to_string()),
            release: text("VITE_SENTRY_RELEASE"),
            traces_sample_rate: rate(text("VITE_SENTRY_TRACES_SAMPLE_RATE").as_deref()),
        })
    }

    /// Where the browser sends: for `connect-src` of the Content-Security-Policy.
    pub fn origin(&self) -> String {
        origin_of(&self.dsn)
    }
}

fn rate(written: Option<&str>) -> f64 {
    written
        .and_then(|written| written.trim().parse::<f64>().ok())
        .filter(|rate| !rate.is_nan())
        .map_or(USUAL_RATE, |rate| rate.clamp(0.0, 1.0))
}
