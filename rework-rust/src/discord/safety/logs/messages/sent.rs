//! The line of the dashboard for a message sent. The analytics and the page of a member read
//! it again: its words can't change.
use runique::prelude::*;
use twilight_model::gateway::payload::incoming::MessageCreate;

use crate::{
    journal::lines::{self, Line},
    kept_settings, known_names,
};
use discord_shared::{messages::places, sending::calls::tag_of};
use guild_discord_logs::publishing::cut;

const LONGEST_DETAILS: usize = 900;
const FILES_NAMED: usize = 5;

pub(super) async fn note(engine: &AEngine, guild_id: &str, message: &MessageCreate) {
    let Some(settings) = kept_settings::of(engine, guild_id).await else {
        return;
    };
    let channel = message.channel_id.get();
    let place = places::counted_in(channel, message.channel_type).await;
    if settings.is_ignored(channel, place) {
        return;
    }
    let Some(guild) = message.guild_id else {
        return;
    };
    let author = &message.author;
    let line = Line {
        guild_id: guild_id.to_string(),
        channel_id: Some(channel.to_string()),
        user: format!("{} (<@{}>)", tag_of(author), author.id),
        action: "Message envoyé".to_string(),
        context: known_names::of_server(guild.get()).await,
        module: "Messages",
        details: details(message),
    };
    lines::add(&engine.db, line);
}

fn details(message: &MessageCreate) -> String {
    let content = message.content.trim();
    let content = if content.is_empty() {
        "_vide_"
    } else {
        content
    };
    let mut parts = vec![format!("ID: {}", message.id), format!("Contenu: {content}")];
    if let Some(answered) = &message.referenced_message {
        parts.push(format!("Réponse à: <@{}>", answered.author.id));
    }
    if !message.attachments.is_empty() {
        let files = message.attachments.iter().take(FILES_NAMED);
        let files: Vec<&str> = files.map(|file| file.url.as_str()).collect();
        parts.push(format!("Pièces jointes: {}", files.join(" | ")));
    }
    cut(&parts.join(" | "), LONGEST_DETAILS)
}
