//! Where the bot may write on the server.
use runique::prelude::serde_json::Value;

use base_discord::server_content::{channel_lists as channels, server};
use dashboard_frame::visit::member_visit::Visit;
use tools::forms::form_choices::Choice;

/// Where the bot may write: every such channel, and those among them that hold
/// plain messages.
#[derive(Default)]
pub(super) struct Places {
    pub(super) all: Vec<Choice>,
    pub(super) written: Vec<Choice>,
}

/// Empty when Discord doesn't answer.
pub(super) async fn places(visit: &Visit) -> Places {
    let Ok(server) = server::server(visit.guild_id()).await else {
        return Places::default();
    };
    let Some(server) = server.as_ref().as_ref() else {
        return Places::default();
    };
    let channels = channels::writable(server);
    let choice_of = |channel: &Value| Choice {
        id: channel["id"].as_str().unwrap_or_default().to_string(),
        name: format!("#{}", channel["name"].as_str().unwrap_or_default()),
    };
    Places {
        all: channels.iter().map(choice_of).collect(),
        written: channels
            .iter()
            .filter(|channel| !matches!(channel["type"].as_str(), Some("forum" | "media")))
            .map(choice_of)
            .collect(),
    }
}
