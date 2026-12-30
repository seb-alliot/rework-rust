//! What the panels write in the channel their server chose for it.
use runique::prelude::{Utc, tracing};

use crate::auto_threads::server_with;
use base_discord::{
    DiscordError,
    requests::messages::{self, Author, Embed, Message},
};
use base_writing::{format::iso_date, sent_values::cut_text};
use guild_channels::threads::thread_panels::applied::AppliedPanel;

const LONGEST_VALUE: usize = 1024;

/// Name, value, and whether it sits beside the others.
pub type Line = (String, String, bool);

/// Nothing depends on it: a channel gone, or closed to the bot, is only told in the logs.
pub async fn note(guild_id: &str, panel: &AppliedPanel, title: String, lines: Vec<Line>) {
    let Some(channel_id) = &panel.log_channel_id else {
        return;
    };
    if let Err(error) = write(guild_id, channel_id, panel, title, lines).await {
        let panel = &panel.id;
        tracing::warn!(%error, guild_id, channel_id, panel, "journal du panneau non écrit");
    }
}

async fn write(
    guild_id: &str,
    channel_id: &str,
    panel: &AppliedPanel,
    title: String,
    lines: Vec<Line>,
) -> Result<(), DiscordError> {
    let server = server_with(guild_id, channel_id).await?;
    let channel = (*server)
        .as_ref()
        .and_then(|server| server.channel(channel_id));
    if !channel.is_some_and(|channel| channel.takes_messages()) {
        return Ok(());
    }
    let lines = lines.into_iter();
    let fields = lines.map(|(name, value, is_beside)| {
        let value = cut_text(&value, LONGEST_VALUE).to_string();
        (name, value, is_beside)
    });
    let embed = Embed {
        author: Some(Author {
            name: panel.name.clone(),
            url: None,
        }),
        title,
        color: panel.colour,
        fields: fields.collect(),
        timestamp: iso_date(&Utc::now().naive_utc()),
        ..Embed::default()
    };
    messages::post(channel_id, &Message::embed(embed)).await?;
    Ok(())
}
