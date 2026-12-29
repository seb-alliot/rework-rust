//! The messages of a copy, posted again by the bot.
use std::collections::HashSet;

use runique::prelude::serde_json::json;
use runique::prelude::tracing;

use base_discord::{
    requests::messages::post_written,
    server_content::server::{ask_server, kind},
};

use super::new_ids::NewIds;
use crate::saved_server::SavedMessage;

/// They notify nobody. The copy holds the newest first: the oldest go first here.
pub(super) async fn put_back(guild_id: &str, saved: &[SavedMessage], ids: &NewIds) {
    if saved.is_empty() {
        return;
    }
    let server = match ask_server(guild_id).await {
        Ok(Some(server)) => server,
        Ok(None) => return,
        Err(error) => {
            tracing::error!(%error, guild_id, "salons illisibles, messages non restaurés");
            return;
        }
    };
    let written_kinds = [kind::TEXT, kind::VOICE, kind::ANNOUNCEMENT, kind::STAGE];
    let written_in: HashSet<&str> = server
        .channels
        .iter()
        .filter(|channel| written_kinds.contains(&channel.kind) || channel.is_thread())
        .map(|channel| channel.id.as_str())
        .collect();

    for message in saved.iter().rev() {
        let channel_id = ids.now(&message.channel_id);
        let is_empty = message.content.is_empty() && message.embeds.is_empty();
        if is_empty || !written_in.contains(channel_id) {
            continue;
        }
        let written = json!({
            "content": message.content,
            "embeds": message.embeds,
            "allowed_mentions": { "parse": [] },
        });
        if let Err(refusal) = post_written(channel_id, written).await {
            tracing::warn!(?refusal, guild_id, channel_id, "message non restauré");
        }
    }
}
