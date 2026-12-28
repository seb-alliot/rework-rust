//! What the steps show of the server on Discord: its channels and its roles.
use runique::prelude::*;

use base_discord::server_content::{
    channel_lists,
    server::{self, Role, Server},
};
use dashboard_frame::visit::server_choices::roles_to_give;
use tools::forms::form_choices::Choice;

/// Empty when Discord doesn't answer: the step can be answered without.
#[derive(Default)]
pub struct ServerContent {
    pub channels: Vec<Choice>,
    pub roles: Vec<ServerRole>,
}

#[derive(Serialize)]
pub struct ServerRole {
    pub id: String,
    pub name: String,
    /// `None` for one without a colour of its own.
    pub color: Option<String>,
}

impl ServerContent {
    /// Asked now: the setup makes channels and roles, which the last answer kept may
    /// not have.
    pub async fn read(guild_id: &str) -> Self {
        match server::ask_server(guild_id).await {
            Ok(server) => server.as_ref().map(Self::of).unwrap_or_default(),
            Err(error) => {
                tracing::warn!(%error, "serveur Discord illisible");
                let kept = server::kept_server(guild_id);
                let kept = kept.as_deref().and_then(Option::as_ref);
                kept.map(Self::of).unwrap_or_default()
            }
        }
    }

    fn of(server: &Server) -> Self {
        let channels = channel_lists::writable_channels(server);
        Self {
            channels: channels
                .into_iter()
                .map(|channel| Choice {
                    id: channel.id.to_owned(),
                    name: format!("#{}", channel.name),
                })
                .collect(),
            roles: roles_to_give(server)
                .into_iter()
                .map(ServerRole::of)
                .collect(),
        }
    }
}

impl ServerRole {
    fn of(role: &Role) -> Self {
        Self {
            id: role.id.clone(),
            name: role.name.clone(),
            color: (role.color != 0).then(|| format!("#{:06x}", role.color)),
        }
    }
}

/// Whether `name` holds one of `words`, in small letters: a guess of what it is for.
pub fn is_about(name: &str, words: &[&str]) -> bool {
    let name = name.to_lowercase();
    words.iter().any(|word| name.contains(word))
}

/// The name of the server, as last read: it doesn't change along the way.
pub async fn server_name(guild_id: &str) -> Option<String> {
    let server = server::server(guild_id).await.ok()?;
    (*server).as_ref().map(|server| server.name.clone())
}
