//! Signing in with Discord (OAuth2).
use reqwest::Url;
use runique::{
    prelude::{Deserialize, serde_json::Value},
    serde::de::DeserializeOwned,
};

use super::api::{HTTP, read};
use crate::DiscordError;
use base_settings::SETTINGS;

pub(super) const AUTHORIZE_URL: &str = "https://discord.com/api/oauth2/authorize";

const TOKEN_URL: &str = "https://discord.com/api/oauth2/token";

const ME_URL: &str = "https://discord.com/api/users/@me";

#[derive(Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    #[serde(default = "Tokens::default_lifetime")]
    expires_in: i64,
}

impl Tokens {
    fn default_lifetime() -> i64 {
        3600
    }

    /// An access token Discord gave earlier, with nothing to renew it.
    pub fn without_renewal(access_token: String, expires_in: i64) -> Self {
        Self {
            access_token,
            refresh_token: None,
            expires_in,
        }
    }

    /// When the access token ends, in milliseconds.
    pub fn expires_at(&self, now: i64) -> i64 {
        now.saturating_add(self.expires_in.max(60).saturating_mul(1000))
    }
}

#[derive(Deserialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub avatar: Option<String>,
}

/// The Discord application a member signs in with, and where it sends them back.
pub struct Application {
    pub client_id: String,
    pub client_secret: String,
    pub return_address: String,
}

impl Application {
    pub fn of_kotbo() -> Self {
        Self {
            client_id: SETTINGS.discord_client_id.clone(),
            client_secret: SETTINGS.discord_client_secret.clone(),
            return_address: SETTINGS.discord_redirect_uri.clone(),
        }
    }
}

/// Discord's page asking the member to sign in.
pub fn authorize_url(
    application: &Application,
    scope: &str,
    state: &str,
    challenge: &str,
) -> Option<String> {
    Url::parse_with_params(
        AUTHORIZE_URL,
        [
            ("client_id", application.client_id.as_str()),
            ("redirect_uri", application.return_address.as_str()),
            ("response_type", "code"),
            ("scope", scope),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
        ],
    )
    .ok()
    .map(Into::into)
}

/// The tokens behind the code Discord sent back with the member.
pub async fn exchange(
    application: &Application,
    code: &str,
    verifier: &str,
) -> Result<Tokens, DiscordError> {
    let grant = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", application.return_address.as_str()),
        ("code_verifier", verifier),
    ];
    request_tokens_as(application, &grant).await
}

/// The same for a sign-in asked without a verifier, which came back to `return_address`.
pub async fn exchange_from(code: &str, return_address: &str) -> Result<Tokens, DiscordError> {
    request_tokens(&[
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", return_address),
    ])
    .await
}

pub async fn renew(application: &Application, refresh_token: &str) -> Result<Tokens, DiscordError> {
    let grant = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
    ];
    request_tokens_as(application, &grant).await
}

/// What Discord gives for `grant`: tokens, and a webhook when one was asked.
pub(super) async fn request_tokens<T: DeserializeOwned>(
    grant: &[(&str, &str)],
) -> Result<T, DiscordError> {
    request_tokens_as(&Application::of_kotbo(), grant).await
}

/// The same for another application than Kotbo's.
async fn request_tokens_as<T: DeserializeOwned>(
    application: &Application,
    grant: &[(&str, &str)],
) -> Result<T, DiscordError> {
    let mut form = vec![
        ("client_id", application.client_id.as_str()),
        ("client_secret", application.client_secret.as_str()),
    ];
    form.extend_from_slice(grant);
    read(HTTP.post(TOKEN_URL).form(&form).send().await?).await
}

pub async fn signed_in_user(access_token: &str) -> Result<User, DiscordError> {
    read(HTTP.get(ME_URL).bearer_auth(access_token).send().await?).await
}

/// What Discord says of the member's own account, as it writes it.
pub async fn own_account(access_token: &str) -> Result<Value, DiscordError> {
    read(HTTP.get(ME_URL).bearer_auth(access_token).send().await?).await
}

/// The accounts elsewhere the member linked to theirs, as Discord writes them.
pub async fn own_connections(access_token: &str) -> Result<Value, DiscordError> {
    let address = format!("{ME_URL}/connections");
    read(HTTP.get(address).bearer_auth(access_token).send().await?).await
}

/// The servers the member is on, as Discord writes them.
pub async fn own_servers(access_token: &str) -> Result<Value, DiscordError> {
    let address = format!("{ME_URL}/guilds");
    read(HTTP.get(address).bearer_auth(access_token).send().await?).await
}
