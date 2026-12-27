//! The bot's own variables, read from the same names: both servers must run
//! with the same values to share their sessions.
pub mod error_tracking;
pub mod repository;

use std::{env, sync::LazyLock};

use reqwest::Url;
use runique::prelude::is_dev;

use error_tracking::ErrorTracking;

/// The instance the bot runs as unless it is a white-label one.
pub const DEFAULT_INSTANCE: &str = "__default__";

pub static SETTINGS: LazyLock<Settings> = LazyLock::new(Settings::from_env);

pub struct Settings {
    pub discord_client_id: String,
    pub discord_client_secret: String,
    pub discord_redirect_uri: String,
    /// The bot's own token: it tells which servers the bot is in.
    pub discord_token: String,
    /// The bot's owner, always a bot administrator.
    pub discord_owner_id: Option<String>,
    /// Encrypts the sessions. Empty when unset: the bot then makes one up at
    /// each start, which nobody else can know.
    pub jwt_secret: String,
    /// Encrypts the secrets of the servers: `CUSTOM_BOT_ENCRYPTION_KEY`, else
    /// `JWT_SECRET`.
    pub secrets_key: Option<String>,
    /// Encrypts the cases of the support teams: `WELLBEING_ENCRYPTION_KEY`,
    /// else `JWT_SECRET`.
    pub wellbeing_key: Option<String>,
    /// Signs the links to files kept for moderation:
    /// `TRANSCRIPT_SIGNING_SECRET`, else `JWT_SECRET`.
    pub link_signing_secret: Option<String>,
    /// Signs the direct links to the MCP server: `MCP_OAUTH_JWT_SECRET`, else
    /// `MCP_OAUTH_CODE_SECRET`, else `JWT_SECRET`.
    pub mcp_signing_secret: Option<String>,
    /// Without its trailing `/`.
    pub dashboard_url: String,
    pub dashboard_origin: String,
    /// Proves to the bot that a website's host was set by this server.
    pub site_proxy_secret: Option<String>,
    /// Other sites whose pages may call the API (`CORS_ALLOWED_ORIGINS`).
    pub extra_origins: Vec<String>,
    /// Whether a server has to go through the setup before its dashboard.
    pub onboarding: bool,
    /// Whether the setup can end with a subscription: Stripe is set, with the
    /// prices of the plan on sale.
    pub sells_plans: bool,
    /// Opens the modules of the paid plans to every server, for whoever works on
    /// Kotbo: `OPEN_ALL=true`.
    pub open_all: bool,
    /// Sentry in the browser, when it is set.
    pub error_tracking: Option<ErrorTracking>,
}

impl Settings {
    /// Called once the `.env` is loaded (`RuniqueConfig::from_env`).
    fn from_env() -> Self {
        let dashboard_url =
            text("DASHBOARD_URL").unwrap_or_else(|| "http://localhost:5173".to_string());
        let billing = text("STRIPE_SECRET_KEY").is_some();
        Self {
            discord_client_id: text("DISCORD_CLIENT_ID").unwrap_or_default(),
            discord_client_secret: text("DISCORD_CLIENT_SECRET").unwrap_or_default(),
            discord_redirect_uri: text("DISCORD_REDIRECT_URI").unwrap_or_default(),
            discord_token: text("DISCORD_TOKEN").unwrap_or_default(),
            discord_owner_id: text("DISCORD_CLIENT_OWNER_ID"),
            jwt_secret: text("JWT_SECRET").unwrap_or_default(),
            secrets_key: text("CUSTOM_BOT_ENCRYPTION_KEY").or_else(|| text("JWT_SECRET")),
            wellbeing_key: text("WELLBEING_ENCRYPTION_KEY").or_else(|| text("JWT_SECRET")),
            link_signing_secret: text("TRANSCRIPT_SIGNING_SECRET").or_else(|| text("JWT_SECRET")),
            mcp_signing_secret: text("MCP_OAUTH_JWT_SECRET")
                .or_else(|| text("MCP_OAUTH_CODE_SECRET"))
                .or_else(|| text("JWT_SECRET")),
            dashboard_origin: origin_of(&dashboard_url),
            dashboard_url: dashboard_url.trim_end_matches('/').to_string(),
            site_proxy_secret: text("SITE_PROXY_SECRET"),
            extra_origins: text("CORS_ALLOWED_ORIGINS")
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|origin| !origin.is_empty())
                .map(origin_of)
                .collect(),
            onboarding: billing || is_dev() || text("ENABLE_ONBOARDING").as_deref() == Some("true"),
            sells_plans: billing
                && text("STRIPE_PRICE_PLUS_MONTHLY").is_some()
                && text("STRIPE_PRICE_PLUS_YEARLY").is_some(),
            open_all: text("OPEN_ALL").as_deref() == Some("true"),
            error_tracking: ErrorTracking::from_env(),
        }
    }

    /// The dashboard's host, with its port unless it is the usual one.
    pub fn dashboard_host(&self) -> &str {
        self.dashboard_origin
            .split_once("://")
            .map_or(self.dashboard_origin.as_str(), |(_, host)| host)
    }

    /// What `/api/config` needs.
    pub fn missing_for_config(&self) -> Vec<&'static str> {
        missing(&[
            ("DISCORD_CLIENT_ID", self.discord_client_id.as_str()),
            ("DISCORD_REDIRECT_URI", self.discord_redirect_uri.as_str()),
        ])
    }

    /// What listing a member's servers needs.
    pub fn missing_for_servers(&self) -> Vec<&'static str> {
        missing(&[
            ("DISCORD_CLIENT_ID", self.discord_client_id.as_str()),
            ("DISCORD_TOKEN", self.discord_token.as_str()),
        ])
    }

    /// What signing in needs.
    pub fn missing_for_login(&self) -> Vec<&'static str> {
        missing(&[
            ("DISCORD_CLIENT_ID", self.discord_client_id.as_str()),
            ("DISCORD_REDIRECT_URI", self.discord_redirect_uri.as_str()),
            ("DISCORD_CLIENT_SECRET", self.discord_client_secret.as_str()),
            ("JWT_SECRET", self.jwt_secret.as_str()),
        ])
    }
}

/// A variable set to something else than spaces.
pub fn text(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

fn missing(settings: &[(&'static str, &str)]) -> Vec<&'static str> {
    settings
        .iter()
        .filter(|(_, value)| value.is_empty())
        .map(|(name, _)| *name)
        .collect()
}

/// `https://host[:port]`, as a browser writes it in `Origin`.
pub fn origin_of(url: &str) -> String {
    Url::parse(url).map_or_else(
        |_| url.trim_end_matches('/').to_string(),
        |url| url.origin().ascii_serialization(),
    )
}
