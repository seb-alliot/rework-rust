//! The dashboards served on their server's own domain, and the one the request under
//! way came by: no other server opens there, whoever asks.
//!
//! A task started on the side (`tokio::spawn`, `JoinSet`) doesn't know the domain
//! visited: what depends on it is decided before.
use std::{
    borrow::Cow,
    sync::{Arc, PoisonError, RwLock},
};

use runique::tokio;

use base_settings::SETTINGS;

pub struct Domain {
    pub host: String,
    /// The port of the instance that serves this server alone.
    pub api_port: Option<i32>,
    pub guild_id: String,
    /// The servers opened there: its own, then the ones of its staff.
    pub guild_ids: Vec<String>,
    /// The server's Discord application, by which its members sign in.
    pub client_id: String,
    /// Opened only when Discord asks for it.
    pub sealed_client_secret: String,
    pub bot_name: Option<String>,
    pub bot_avatar_url: Option<String>,
    /// Whether its server's dashboard opens nowhere else.
    pub is_exclusive: bool,
}

impl Domain {
    pub fn address(&self) -> String {
        format!("https://{}", self.host)
    }

    pub fn opens(&self, guild_id: &str) -> bool {
        self.guild_ids.iter().any(|id| id == guild_id)
    }
}

/// As last read: a database that can't be read empties nothing.
static SERVED: RwLock<Vec<Arc<Domain>>> = RwLock::new(Vec::new());

tokio::task_local! {
    static VISITED: Arc<Domain>;
}

pub fn remember(domains: Vec<Arc<Domain>>) {
    *SERVED.write().unwrap_or_else(PoisonError::into_inner) = domains;
}

/// Empty when nothing was read since this server started.
pub fn served() -> Vec<Arc<Domain>> {
    SERVED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// The domain a `Host` header names, with or without a port.
pub fn served_on(host: &str) -> Option<Arc<Domain>> {
    let host = without_port(host.trim());
    SERVED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|domain| domain.host.eq_ignore_ascii_case(host))
        .cloned()
}

fn without_port(host: &str) -> &str {
    host.rsplit_once(':')
        .filter(|(_, port)| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(host, |(host, _)| host)
}

/// Runs `answer` as asked on `domain`.
pub async fn visiting<F: Future>(domain: Arc<Domain>, answer: F) -> F::Output {
    VISITED.scope(domain, answer).await
}

/// `None` on Kotbo's own address.
pub fn visited() -> Option<Arc<Domain>> {
    VISITED.try_with(Arc::clone).ok()
}

/// Whether the domain visited is another server's: closed even to who administers the
/// bot.
pub fn is_out_of_reach(guild_id: &str) -> bool {
    VISITED
        .try_with(|domain| !domain.opens(guild_id))
        .unwrap_or(false)
}

/// Whether the server opens on its own domain only, and is asked from elsewhere. Only
/// a domain served counts: once it is lost, the server opens here again.
pub fn is_only_elsewhere(guild_id: &str) -> bool {
    visited().is_none()
        && SERVED
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|domain| domain.is_exclusive && domain.guild_id == guild_id)
}

/// Whether the address visited keeps the server from the member. `is_bot_admin`: whom
/// a domain of its own doesn't stop.
pub fn is_closed_here(guild_id: &str, is_bot_admin: bool) -> bool {
    is_out_of_reach(guild_id) || (!is_bot_admin && is_only_elsewhere(guild_id))
}

/// Where the dashboard is visited, without a `/` at the end: the start of the addresses
/// its pages show.
pub fn dashboard_url() -> Cow<'static, str> {
    match visited() {
        Some(domain) => domain.address().into(),
        None => SETTINGS.dashboard_url.as_str().into(),
    }
}
