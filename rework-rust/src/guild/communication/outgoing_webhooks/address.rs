//! Where a webhook may be sent. An administrator of a server writes the address:
//! unchecked, it would reach the bot's own network, its database for one.
use reqwest::Url;

use base_web::outside_addresses::{host_of, is_inside};
use base_writing::sent_values::length;

const LONGEST: usize = 2048;

/// The address `sent`, as it is saved. The error is the text that says why it is
/// refused.
pub fn checked(sent: &str) -> Result<Url, &'static str> {
    let sent = sent.trim();
    if sent.is_empty() {
        return Err("api.webhook_url_missing");
    }
    if length(sent) > LONGEST {
        return Err("api.webhook_url_long");
    }
    let url = Url::parse(sent).map_err(|_| "api.webhook_url_invalid")?;
    if url.scheme() != "https" {
        return Err("api.webhook_url_https");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("api.webhook_url_credentials");
    }
    // The usual port isn't given.
    if url.port().is_some() {
        return Err("api.webhook_url_port");
    }
    let host = host_of(&url);
    if is_inside(host) {
        return Err("api.webhook_url_internal");
    }
    // Discord expects its own messages there, and would refuse each event.
    let is_discord = ["discord.com", "discordapp.com"].iter().any(|domain| {
        host.strip_suffix(domain)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'))
    });
    if is_discord && url.path().starts_with("/api/webhooks") {
        return Err("api.webhook_url_discord");
    }
    Ok(url)
}
