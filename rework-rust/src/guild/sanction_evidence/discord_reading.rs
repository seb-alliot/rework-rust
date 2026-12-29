//! What Discord and the journal of the messages still hold of someone.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use base_discord::{
    DiscordError,
    requests::{a_few_at_once, api::as_bot},
};
use base_writing::format::{is_discord_id, iso_date};
use entities_measures::message_log;

/// The channels, or the messages, asked for at the same time.
pub(super) const AT_ONCE: usize = 5;
const PAGE: usize = 100;
/// The messages gone through in a channel before giving up.
const MOST_SCANNED: usize = 400;

pub(super) fn is_by(message: &Value, author_id: &str) -> bool {
    message["author"]["id"].as_str() == Some(author_id)
}

/// The place of a message in time: Discord numbers them as they come.
pub(super) fn order_of(message: &Value) -> u64 {
    let id = message["id"].as_str().unwrap_or_default();
    id.parse().unwrap_or(0)
}

/// The last messages of `author_id` in the channel, the newest first, and whether there
/// may be others further up.
pub(super) async fn latest_of(
    channel_id: &str,
    author_id: &str,
    most: usize,
) -> Result<(Vec<Value>, bool), DiscordError> {
    let mut found: Vec<Value> = Vec::new();
    let (mut scanned, mut before) = (0, String::new());
    while scanned < MOST_SCANNED {
        let path = format!("/channels/{channel_id}/messages?limit={PAGE}{before}");
        let page: Vec<Value> = as_bot(&path).await?;
        let (read, last) = (page.len(), page.last().map(order_of));
        scanned += read;
        found.extend(page.into_iter().filter(|message| is_by(message, author_id)));
        if found.len() >= most {
            found.truncate(most);
            return Ok((found, false));
        }
        let Some(last) = last.filter(|_| read == PAGE) else {
            return Ok((found, false));
        };
        before = format!("&before={last}");
    }
    Ok((found, true))
}

/// Those of `ids` the channel still has, whoever wrote them.
pub(super) async fn still_there(channel_id: &str, ids: &[String]) -> Vec<Value> {
    let ids = ids.iter().filter(|id| is_discord_id(id));
    let asked = ids.map(|id| {
        let path = format!("/channels/{channel_id}/messages/{id}");
        async move { as_bot::<Value>(&path).await.ok() }
    });
    let found = a_few_at_once(AT_ONCE, asked.collect()).await;
    found.into_iter().flatten().collect()
}

/// The deleted messages of `author_id` the server kept, the newest first.
pub(super) async fn deleted_of(
    db: &ADb,
    guild_id: &str,
    author_id: &str,
    most: u64,
) -> Result<Vec<message_log::Model>, DbErr> {
    search!(message_log::Entity =>
        GuildId eq guild_id, AuthorId eq author_id, DeletedAt not_null, desc CreatedAt)
    .limit(most)
    .all(db)
    .await
}

/// A deleted message as Discord would describe it: only its text and its files were
/// kept.
// Bot: transcriptData.ts, `serializeDeletedLog`.
pub(super) fn as_on_discord(kept: &message_log::Model) -> Value {
    let files = kept.attachments.as_ref().and_then(Value::as_array);
    let files = files.into_iter().flatten().enumerate();
    let files: Vec<Value> = files
        .map(|(place, file)| {
            json!({
                "id": format!("{}-{place}", kept.message_id),
                "filename": file["name"],
                "url": file["url"],
                "proxy_url": file["url"],
                "size": 0,
                "content_type": file["contentType"],
            })
        })
        .collect();
    json!({
        "id": kept.message_id,
        "channel_id": kept.channel_id,
        "type": 0,
        "author": {
            "id": kept.author_id,
            "username": kept.author_name,
            "global_name": kept.author_name,
            "discriminator": "0",
            "avatar": kept.author_avatar.as_deref().and_then(picture_in),
            "bot": kept.is_bot,
        },
        "content": kept.content,
        "timestamp": iso_date(&kept.created_at),
        "edited_timestamp": kept.edited_at.as_ref().map(iso_date),
        "tts": false,
        "mention_everyone": false,
        "mentions": [],
        "mention_roles": [],
        "attachments": files,
        "embeds": [],
        "pinned": false,
    })
}

/// The hash of an account's picture, in its address.
fn picture_in(address: &str) -> Option<&str> {
    let (_, place) = address.split_once("/avatars/")?;
    let (_, file) = place.split_once('/')?;
    file.split(['.', '?']).next()
}
