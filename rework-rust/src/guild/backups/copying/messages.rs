//! The latest messages of each channel, as a copy keeps them.
use runique::{
    chrono::{TimeDelta, Utc},
    prelude::{
        serde_json::{Value, json},
        tracing,
    },
};

use base_discord::{
    requests::messages::{Page, Posted, history},
    server_content::server::{Channel, Server, kind},
};
use base_writing::{format::iso_date, sent_values::date_in};

use crate::saved_server::{SavedMessage, is_hidden_name};

const MOST_BY_CHANNEL: u8 = 50;

/// Those of the last `days`, fifty by channel at the most. A channel that can't be read
/// doesn't stop the others.
pub(super) async fn latest(server: &Server, days: i64) -> Vec<SavedMessage> {
    let since = (Utc::now() - TimeDelta::days(days)).naive_utc();
    let mut saved = Vec::new();
    for channel in server.channels.iter().filter(|channel| is_read(channel)) {
        let posted = match history(&channel.id, MOST_BY_CHANNEL, Page::Latest).await {
            Ok(posted) => posted,
            Err(error) => {
                tracing::warn!(%error, channel_id = channel.id, "messages non sauvegardés");
                continue;
            }
        };
        let kept = posted.into_iter().filter(|message| {
            let is_recent = date_in(&message.timestamp).is_none_or(|date| date >= since);
            let says_something = !message.content.is_empty()
                || !message.embeds.is_empty()
                || !message.attachments.is_empty();
            is_recent && says_something
        });
        saved.extend(kept.map(as_saved));
    }
    saved
}

fn is_read(channel: &Channel) -> bool {
    let is_written_in = matches!(
        channel.kind,
        kind::TEXT | kind::VOICE | kind::ANNOUNCEMENT | kind::STAGE
    );
    (is_written_in || channel.is_thread()) && !is_hidden_name(&channel.name)
}

fn as_saved(message: Posted) -> SavedMessage {
    let in_utc = |text: &str| date_in(text).map(|date| iso_date(&date));
    SavedMessage {
        timestamp: in_utc(&message.timestamp).unwrap_or(message.timestamp),
        edited_timestamp: message.edited_timestamp.as_deref().and_then(in_utc),
        id: message.id,
        channel_id: message.channel_id,
        author_id: message.author.id,
        content: message.content,
        attachments: message
            .attachments
            .into_iter()
            .map(|file| file.url)
            .collect(),
        embeds: message.embeds,
        reactions: message.reactions.iter().map(reaction).collect(),
    }
}

/// An emoji of a server is named with its identifier, the others by themselves.
fn reaction(posted: &Value) -> Value {
    let emoji = &posted["emoji"];
    let named = if emoji["id"].is_null() {
        emoji["name"].clone()
    } else {
        json!({ "id": emoji["id"], "name": emoji["name"] })
    };
    json!({ "emoji": named, "count": posted["count"] })
}
