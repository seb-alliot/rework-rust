//! The Discord application a member signs in with.
use runique::prelude::tracing;

use base_discord::{DiscordError, requests::oauth::Application};
use base_security::secret_box;
use base_web::custom_domain::visited;

/// On a server's own domain, the server's: the only one that knows this domain. A session
/// opened there is renewed there, by the same one.
pub fn application_visited() -> Result<Application, DiscordError> {
    let Some(domain) = visited() else {
        return Ok(Application::of_kotbo());
    };
    let Some(client_secret) = secret_box::open(&domain.sealed_client_secret) else {
        tracing::error!(host = domain.host, "secret Discord du domaine illisible");
        let cause = "application Discord du domaine illisible".to_string();
        return Err(DiscordError::Unavailable(cause));
    };
    Ok(Application {
        client_id: domain.client_id.clone(),
        client_secret,
        return_address: format!("{}/api/auth/discord/callback", domain.address()),
    })
}
