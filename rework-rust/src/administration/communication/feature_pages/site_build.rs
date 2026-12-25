//! Building Kotbo's website again, so that it shows the pages just changed.
use std::sync::atomic::{AtomicU64, Ordering};

use reqwest::header::{ACCEPT, AUTHORIZATION, USER_AGENT};
use runique::prelude::serde_json::json;
use runique::prelude::*;
use tokio::time::Duration;

use base_discord::requests::api::HTTP;
use base_settings::text;

const USUAL_REPOSITORY: &str = "Kotbo-Bot/Landing-Page";
/// Three pages corrected in a row build the website once.
const WAIT: Duration = Duration::from_secs(60);

static LAST_ASKED: AtomicU64 = AtomicU64::new(0);

fn deploy_token() -> Option<String> {
    text("LANDING_DEPLOY_TOKEN")
}

/// Whether the website can be built from here.
pub fn is_configured() -> bool {
    deploy_token().is_some()
}

/// Asks GitHub for a build, a minute after the last page changed.
pub fn ask() {
    let Some(token) = deploy_token() else {
        return;
    };
    let asked = LAST_ASKED.fetch_add(1, Ordering::Relaxed) + 1;
    tokio::spawn(async move {
        tokio::time::sleep(WAIT).await;
        // Another page changed meanwhile: its own build will show this one.
        if LAST_ASKED.load(Ordering::Relaxed) == asked {
            build(&token).await;
        }
    });
}

async fn build(token: &str) {
    let repository = text("LANDING_REPO").unwrap_or_else(|| USUAL_REPOSITORY.to_string());
    let answer = HTTP
        .post(format!(
            "https://api.github.com/repos/{repository}/dispatches"
        ))
        .header(ACCEPT, "application/vnd.github+json")
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header(USER_AGENT, "kotbo-feature-pages")
        .json(&json!({ "event_type": "feature-pages" }))
        .send()
        .await;
    match answer {
        Ok(answer) if answer.status().is_success() => {}
        Ok(answer) => {
            let status = answer.status().as_u16();
            tracing::warn!(status, "reconstruction du site refusée par GitHub");
        }
        Err(error) => tracing::error!(%error, "reconstruction du site impossible"),
    }
}
