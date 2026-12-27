//! The channels and the roles of the server, by their names.
use runique::prelude::*;

use base_discord::server_content::{channel_lists, server};
use tools::forms::form_choices::{Choice, with_sign};

/// None of them when Discord doesn't answer.
#[derive(Default)]
pub struct ServerNames {
    pub channels: Vec<Choice>,
    /// The name of each role.
    pub roles: HashMap<String, String>,
}

impl ServerNames {
    pub async fn ask(guild_id: &str) -> Self {
        let Ok(server) = server::server(guild_id).await else {
            return Self::default();
        };
        let Some(server) = server.as_ref() else {
            return Self::default();
        };
        let roles = server.roles.iter();
        Self {
            channels: channel_lists::writable(server)
                .iter()
                .map(with_sign)
                .collect(),
            roles: roles
                .map(|role| (role.id.clone(), role.name.clone()))
                .collect(),
        }
    }
}
