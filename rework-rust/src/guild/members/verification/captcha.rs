//! Cloudflare's captcha, Turnstile, for the verifications without a sign-in.
use reqwest::Client;
use runique::prelude::*;

use base_settings::text as setting;

const CHECK: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
/// What the widget of the page is drawn for.
const ACTION: &str = "verify";

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("the HTTP client can be built")
});

/// The public one, for the browser.
pub(super) fn site_key() -> Option<String> {
    setting("TURNSTILE_SITE_KEY")
}

pub(super) fn secret() -> Option<String> {
    setting("TURNSTILE_SECRET_KEY")
}

/// Whether Cloudflare holds `answer` for right, given on one of our sites.
pub(super) async fn is_solved(
    secret: &str,
    answer: &str,
    ip: Option<&str>,
) -> Result<bool, reqwest::Error> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Verdict {
        success: bool,
        action: Option<String>,
        hostname: Option<String>,
    }

    let mut form = vec![("secret", secret), ("response", answer)];
    form.extend(ip.map(|ip| ("remoteip", ip)));
    let checked = HTTP.post(CHECK).form(&form).send().await?;
    if !checked.status().is_success() {
        return Ok(false);
    }
    let verdict: Verdict = checked.json().await?;
    let is_ours = verdict
        .action
        .is_none_or(|action| action.is_empty() || action == ACTION);
    let hosts = setting("TURNSTILE_HOSTNAMES").unwrap_or_default();
    let mut hosts = hosts
        .split(',')
        .map(str::trim)
        .filter(|host| !host.is_empty())
        .peekable();
    let hostname = verdict.hostname.unwrap_or_default();
    let is_here = hosts.peek().is_none() || hosts.any(|host| host == hostname);
    Ok(verdict.success && is_ours && is_here)
}
