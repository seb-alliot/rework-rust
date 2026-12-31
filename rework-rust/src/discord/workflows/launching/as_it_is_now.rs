//! The server and the member as an event leaves them. Discord's answers are kept for a few
//! seconds: what has just changed would be read as it was before.
use runique::prelude::{Arc, serde_json::Value, tracing};

use base_discord::{
    DiscordError,
    server_content::server::{self, Server},
};

/// Where an event may name a channel.
const CHANNELS: [&str; 4] = ["channelId", "threadId", "toChannelId", "fromChannelId"];

/// The server where `event` happened, asked again when it names a channel not known yet.
pub async fn server(
    here: &str,
    event: &str,
    payload: &Value,
) -> Result<Arc<Option<Server>>, DiscordError> {
    let kept = server::server(here).await?;
    let is_late = match (&*kept, event) {
        // Gone for good.
        (None, _) | (_, "channel:delete") => false,
        // The number of boosts changed.
        (_, "member:boost" | "member:unboost") => true,
        (Some(server), _) => {
            let named = CHANNELS.into_iter().filter_map(|key| payload[key].as_str());
            let mut unknown = named.filter(|id| server.channel(id).is_none());
            unknown.next().is_some()
        }
    };
    if is_late {
        server::read_again(here).await
    } else {
        Ok(kept)
    }
}

/// Asks for the member again when `event` is about what they are on the server.
pub async fn renew_member(here: &str, event: &str, payload: &Value) {
    let is_changed = matches!(
        event,
        "member:join"
            | "member:join:invite"
            | "member:leave"
            | "member:role-added"
            | "member:role-removed"
            | "member:nickname"
            | "member:boost"
            | "member:unboost"
            | "member:tag"
    );
    let Some(user_id) = payload["userId"].as_str().filter(|_| is_changed) else {
        return;
    };
    if let Err(error) = server::read_member_again(here, user_id).await {
        tracing::warn!(%error, here, user_id, "membre d'une automatisation non relu");
    }
}
