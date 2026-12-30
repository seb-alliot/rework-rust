//! Whom the lock lets do: the owner of the server, and the roles it trusts.
use runique::prelude::tracing;

use super::{insisting::insisting, settings::Settings};
use base_discord::server_content::server::{self, Server};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    Given,
    Denied,
    /// Discord didn't say which roles they have.
    Unknown,
}

/// Asked to Discord each time: who has just lost a role isn't trusted any more.
pub async fn trust_in(server: &Server, settings: &Settings, user_id: &str) -> Trust {
    if server.belongs_to(user_id) {
        return Trust::Given;
    }
    let trusted = settings.trusted_roles();
    if trusted.is_empty() {
        return Trust::Denied;
    }
    match insisting(|| server::ask_member(server.id(), user_id)).await {
        Ok(Some(member)) if trusted.iter().any(|role| member.has_role(role)) => Trust::Given,
        Ok(_) => Trust::Denied,
        Err(error) => {
            tracing::error!(%error, user_id, "verrou : rôles de l'auteur non lus");
            Trust::Unknown
        }
    }
}
