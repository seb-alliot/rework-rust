//! Sends an entry of the voice journal where the server chose, in the shape it chose, and
//! keeps it for the dashboard (`logDispatch.ts`, `sendLogEmbed`).
use runique::prelude::*;

use base_bot::told::live_updates::{AUDIT_LOGS, tell_pages};
use base_discord::requests::messages::{Embed, post};
use base_writing::sent_values::cut_text;
use entities_settings::dashboard_audit_log as line;
use guild_discord_logs::publishing::{self, on_one_line};

use crate::around::Around;

/// The event of the journals it is.
const EVENT: &str = "voice_panel";

const LONGEST_DETAILS: usize = 2000;

pub async fn send(
    around: &Around,
    embed: Embed,
    tag: &str,
    channel_id: &str,
    category_id: Option<&str>,
) {
    let guild_id = around.guild_id.as_str();
    let sources: Vec<&str> = std::iter::once(channel_id).chain(category_id).collect();
    let route = match publishing::route(around.db(), guild_id, EVENT, &sources).await {
        Ok(Some(route)) => route,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, guild_id, "journal vocal non envoyé");
            return;
        }
    };

    keep(around, &embed, tag, channel_id).await;
    // It may be gone since it was chosen.
    let server = around.server();
    let is_there = |id: &String| {
        let channel = server.channel(id);
        channel.is_some_and(|channel| channel.takes_messages())
    };
    if let Some(destination) = route.channel_id.filter(is_there) {
        let message = publishing::shaped(embed, &route.format);
        if let Err(error) = post(&destination, &message).await {
            tracing::warn!(%error, guild_id, channel_id = destination, "journal vocal non posté");
        }
    }
}

/// The line of the dashboard, which keeps every field, even without a channel to post in.
async fn keep(around: &Around, embed: &Embed, tag: &str, channel_id: &str) {
    let fields = embed.fields.iter();
    let details = fields.map(|(name, value, _)| format!("{name}: {}", on_one_line(value)));
    let details = details.collect::<Vec<_>>().join(" | ");
    let action = embed
        .title
        .trim_start_matches(|c: char| !c.is_alphanumeric());
    let line = line::ActiveModel {
        guild_id: Set(around.guild_id.clone()),
        channel_id: Set(Some(channel_id.to_string())),
        user: Set(tag.to_string()),
        action: Set(action.trim().to_string()),
        context: Set(around.server().name.clone()),
        module: Set("Logs avancés".to_string()),
        event_type: Set("Discord".to_string()),
        details: Set(cut_text(&details, LONGEST_DETAILS).to_string()),
        ..Default::default()
    };
    match line.insert(around.db()).await {
        Ok(_) => tell_pages(&around.guild_id, AUDIT_LOGS),
        Err(error) => {
            let guild_id = &around.guild_id;
            tracing::warn!(%error, guild_id, "journal vocal non gardé pour le tableau de bord");
        }
    }
}
