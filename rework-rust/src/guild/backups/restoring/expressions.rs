//! The emojis and the stickers of a copy: those whose name is free are added again.
use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use runique::{
    axum::body::Bytes,
    prelude::{serde_json::Value, tracing},
};

use base_discord::{
    requests::{api::HTTP, attached_files::AttachedFile},
    server_content::expressions::{add_emoji, add_sticker, emojis, stickers},
};

use crate::saved_server::{SavedEmoji, SavedSticker};

const PATIENCE: Duration = Duration::from_secs(15);
/// Discord takes no bigger emoji, sticker or role icon.
const HEAVIEST: u64 = 1024 * 1024;
/// A copy may come from a file written by hand: only Discord's own files are fetched.
const DISCORD_FILES: [&str; 2] = [
    "https://cdn.discordapp.com/",
    "https://media.discordapp.net/",
];

pub(super) struct Picture {
    /// `image/png` and the like.
    kind: String,
    content: Bytes,
}

impl Picture {
    /// As Discord takes one in a request.
    pub fn as_address(&self) -> String {
        format!(
            "data:{};base64,{}",
            self.kind,
            STANDARD.encode(&self.content)
        )
    }
}

/// The file at `address`, `None` when it can't be had.
pub(super) async fn picture_at(address: &str) -> Option<Picture> {
    if !DISCORD_FILES.iter().any(|place| address.starts_with(place)) {
        return None;
    }
    let answer = HTTP.get(address).timeout(PATIENCE).send().await.ok()?;
    let answer = answer.error_for_status().ok()?;
    if answer.content_length().is_some_and(|size| size > HEAVIEST) {
        return None;
    }
    let kind = answer.headers().get("content-type")?;
    let kind = kind.to_str().ok()?.to_string();
    let content = answer.bytes().await.ok()?;
    Some(Picture { kind, content })
}

pub(super) async fn put_emojis_back(guild_id: &str, saved: &[SavedEmoji]) {
    if saved.is_empty() {
        return;
    }
    let there = match emojis(guild_id).await {
        Ok(there) => there,
        Err(error) => {
            tracing::warn!(%error, guild_id, "émojis illisibles, non restaurés");
            return;
        }
    };
    for emoji in saved {
        if there.iter().any(|known| known.name == emoji.name) {
            continue;
        }
        let Some(picture) = picture_at(&emoji.url).await else {
            tracing::warn!(guild_id, emoji = emoji.name, "image d'un émoji introuvable");
            continue;
        };
        let added = add_emoji(guild_id, &emoji.name, &picture.as_address(), "").await;
        if let Err(error) = added {
            tracing::warn!(%error, guild_id, emoji = emoji.name, "émoji non restauré");
        }
    }
}

pub(super) async fn put_stickers_back(guild_id: &str, saved: &[SavedSticker]) {
    if saved.is_empty() {
        return;
    }
    let there = match stickers(guild_id).await {
        Ok(there) => there,
        Err(error) => {
            tracing::warn!(%error, guild_id, "stickers illisibles, non restaurés");
            return;
        }
    };
    for sticker in saved {
        if there.iter().any(|known| known.name == sticker.name) {
            continue;
        }
        let Some(picture) = picture_at(&sticker.url).await else {
            tracing::warn!(
                guild_id,
                sticker = sticker.name,
                "image d'un sticker introuvable"
            );
            continue;
        };
        let tags = match &sticker.tags {
            Value::Array(tags) => {
                let tags: Vec<&str> = tags.iter().filter_map(Value::as_str).collect();
                tags.join(",")
            }
            tags => tags.as_str().unwrap_or_default().to_string(),
        };
        let file = AttachedFile {
            name: file_name(&sticker.url),
            content: picture.content,
        };
        let description = sticker.description.as_deref().unwrap_or_default();
        let added = add_sticker(guild_id, &sticker.name, description, &tags, &file, "").await;
        if let Err(error) = added {
            tracing::warn!(%error, guild_id, sticker = sticker.name, "sticker non restauré");
        }
    }
}

/// Discord knows the kind of a sticker by the end of its name.
fn file_name(address: &str) -> String {
    let path = address.split('?').next().unwrap_or_default();
    path.rsplit('/').next().unwrap_or_default().to_string()
}
