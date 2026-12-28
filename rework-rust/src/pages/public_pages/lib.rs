//! The pages a server opens to people who have no dashboard: its forms, its
//! ban appeals, the transcripts of its tickets, its support desk, the
//! verification of its newcomers, the Wrapped it shares and, under its own
//! address, its rankings and its events. Each one is a page of its own, without
//! the dashboard's menu around it.
pub mod appeal;
pub mod form;
mod questions;
mod routes;
pub mod server;
pub mod support;
pub mod transcript;
pub mod verification;
pub mod wrapped;

pub use routes::routes;
use runique::prelude::*;

use base_auth::session::Session;
use dashboard_frame::rendered;

/// Whoever fills a page in, as the session knows them.
#[derive(Serialize)]
pub struct Visitor {
    id: String,
    username: String,
    initial: String,
    avatar_url: Option<String>,
}

impl Visitor {
    pub fn of(session: &Session) -> Self {
        let avatar_url = session.avatar.as_ref().map(|avatar| {
            format!(
                "https://cdn.discordapp.com/avatars/{}/{avatar}.png",
                session.user_id
            )
        });
        Self {
            id: session.user_id.clone(),
            username: session.username.clone(),
            initial: session
                .username
                .chars()
                .next()
                .map(|first| first.to_uppercase().to_string())
                .unwrap_or_default(),
            avatar_url,
        }
    }
}

/// Whether `id` can be written in an address as it is.
pub fn is_plain(id: &str) -> bool {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    !id.is_empty() && id.len() <= 128 && id.chars().all(is_plain)
}
