//! All that holds messages the bot can read again: channels, threads open or archived,
//! posts of a forum.
// Bot: aegisTrainingSync.ts, `collectTargets`.
use runique::{
    prelude::{Deserialize, Duration, tokio, tracing},
    urlencoding,
};

use crate::refused;
use base_discord::{
    DiscordError,
    requests::api::as_bot,
    rights::permissions::{READ_MESSAGE_HISTORY, VIEW_CHANNEL},
    server_content::server::{self, Server, kind},
};
use discord_shared::failures::Failed;

const READ: u128 = VIEW_CHANNEL | READ_MESSAGE_HISTORY;
const BETWEEN_PAGES: Duration = Duration::from_millis(250);

pub struct Channel {
    /// Discord counts up: the smallest is the oldest.
    pub id: u64,
    pub name: String,
    pub kind: u8,
    /// The channel of a thread, the category of a channel.
    pub parent_id: Option<String>,
    pub last_message_id: Option<String>,
}

#[derive(Deserialize)]
struct Archived {
    threads: Vec<Thread>,
    #[serde(default)]
    has_more: bool,
}

#[derive(Deserialize)]
struct Thread {
    id: String,
    #[serde(rename = "type")]
    kind: u8,
    #[serde(default)]
    name: String,
    #[serde(default)]
    parent_id: Option<String>,
    #[serde(default)]
    last_message_id: Option<String>,
    thread_metadata: State,
}

#[derive(Deserialize)]
struct State {
    archive_timestamp: String,
}

/// The oldest first: what was read is told by the last one done.
pub async fn readable(server: &Server) -> Result<Vec<Channel>, Failed> {
    let bot_id = server::bot_id().await.map_err(refused)?;
    let bot = server::member(server.id(), &bot_id)
        .await
        .map_err(refused)?;
    let Some(bot) = (*bot).as_ref() else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    let seen = server
        .channels
        .iter()
        .filter(|channel| server.allows(&channel.id, bot, READ));
    for channel in seen {
        if channel.takes_messages()
            && let Ok(id) = channel.id.parse()
        {
            found.push(Channel {
                id,
                name: channel.name.clone(),
                kind: channel.kind,
                parent_id: channel.parent_id().map(str::to_string),
                last_message_id: channel.last_message_id.clone(),
            });
        }
        let has_threads = matches!(
            channel.kind,
            kind::TEXT | kind::ANNOUNCEMENT | kind::FORUM | kind::MEDIA
        );
        if has_threads && let Err(error) = add_archived(&channel.id, &mut found).await {
            let channel_id = channel.id.as_str();
            tracing::warn!(%error, channel_id, "fils archivés illisibles");
        }
    }
    found.sort_by_key(|channel| channel.id);
    found.dedup_by_key(|channel| channel.id);
    Ok(found)
}

/// The public ones, the last archived first.
async fn add_archived(channel_id: &str, found: &mut Vec<Channel>) -> Result<(), DiscordError> {
    let mut before = String::new();
    loop {
        let path = format!("/channels/{channel_id}/threads/archived/public?limit=100{before}");
        let page: Archived = as_bot(&path).await?;
        let Some(last) = page.threads.last() else {
            return Ok(());
        };
        let since = &last.thread_metadata.archive_timestamp;
        before = format!("&before={}", urlencoding::encode(since));
        let threads = page.threads.into_iter().filter_map(|thread| {
            Some(Channel {
                id: thread.id.parse().ok()?,
                name: thread.name,
                kind: thread.kind,
                parent_id: thread.parent_id,
                last_message_id: thread.last_message_id,
            })
        });
        found.extend(threads);
        if !page.has_more {
            return Ok(());
        }
        tokio::time::sleep(BETWEEN_PAGES).await;
    }
}
