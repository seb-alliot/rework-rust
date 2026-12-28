//! A webhook a member opens on Discord's own page, in a channel they choose, for
//! the bot to post there once.
use reqwest::Url;
use runique::prelude::Deserialize;

use super::{
    oauth::{AUTHORIZE_URL, request_tokens},
    webhooks::WebhookKey,
};
use crate::DiscordError;
use base_settings::SETTINGS;

#[derive(Deserialize)]
struct Given {
    webhook: Opened,
}

#[derive(Deserialize)]
struct Opened {
    id: String,
    token: String,
    guild_id: Option<String>,
    channel_id: Option<String>,
}

/// To be removed once it has served: nothing of it is kept.
pub struct SharedWebhook {
    pub key: WebhookKey,
    pub guild_id: Option<String>,
    pub channel_id: Option<String>,
}

/// Discord's page asking the member where to post.
pub fn authorize_url(redirect_uri: &str, state: &str) -> Option<String> {
    Url::parse_with_params(
        AUTHORIZE_URL,
        [
            ("client_id", SETTINGS.discord_client_id.as_str()),
            ("redirect_uri", redirect_uri),
            ("response_type", "code"),
            ("scope", "webhook.incoming"),
            ("state", state),
        ],
    )
    .ok()
    .map(Into::into)
}

/// The webhook behind the code Discord sent back with the member.
pub async fn exchange(code: &str, redirect_uri: &str) -> Result<SharedWebhook, DiscordError> {
    let given: Given = request_tokens(&[
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
    ])
    .await?;
    let Opened {
        id,
        token,
        guild_id,
        channel_id,
    } = given.webhook;
    let key = WebhookKey::new(&id, &token)
        .ok_or_else(|| DiscordError::Unavailable("webhook illisible".to_owned()))?;
    Ok(SharedWebhook {
        key,
        guild_id,
        channel_id,
    })
}
