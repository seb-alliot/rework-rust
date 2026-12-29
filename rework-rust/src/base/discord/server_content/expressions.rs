//! The emojis and the stickers of a server.
use reqwest::Method;
use runique::prelude::{Deserialize, Serialize};

use crate::{
    DiscordError,
    requests::{
        api::{as_bot, change, change_with_files},
        attached_files::{AttachedFile, Form},
        checked_id,
    },
};

#[derive(Deserialize)]
pub struct Emoji {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub animated: bool,
    /// Whether the server can still use it: its boosts may have ended.
    #[serde(default)]
    pub available: bool,
}

#[derive(Deserialize)]
pub struct Sticker {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// The emojis it goes with.
    #[serde(default)]
    pub tags: String,
    /// 1 for PNG, 2 for APNG, 3 for Lottie, 4 for GIF.
    pub format_type: u8,
}

impl Emoji {
    /// Where Discord serves its picture.
    pub fn address(&self) -> String {
        let (id, format) = (&self.id, if self.animated { "gif" } else { "png" });
        format!("https://cdn.discordapp.com/emojis/{id}.{format}?size=64")
    }
}

impl Sticker {
    /// Where Discord serves its picture.
    pub fn address(&self) -> String {
        let (place, format) = match self.format_type {
            3 => ("cdn.discordapp.com", "json"),
            4 => ("media.discordapp.net", "gif"),
            _ => ("cdn.discordapp.com", "png"),
        };
        format!("https://{place}/stickers/{}.{format}", self.id)
    }
}

pub async fn emojis(guild_id: &str) -> Result<Vec<Emoji>, DiscordError> {
    as_bot(&format!("/guilds/{}/emojis", checked_id(guild_id)?)).await
}

/// Adds an emoji. `image` is written `data:image/png;base64,…`.
pub async fn add_emoji(
    guild_id: &str,
    name: &str,
    image: &str,
    reason: &str,
) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct NewEmoji<'a> {
        name: &'a str,
        image: &'a str,
    }

    let path = format!("/guilds/{}/emojis", checked_id(guild_id)?);
    change(Method::POST, &path, &NewEmoji { name, image }, reason).await?;
    Ok(())
}

pub async fn stickers(guild_id: &str) -> Result<Vec<Sticker>, DiscordError> {
    as_bot(&format!("/guilds/{}/stickers", checked_id(guild_id)?)).await
}

/// Adds a sticker, with the emojis it goes with in `tags`.
pub async fn add_sticker(
    guild_id: &str,
    name: &str,
    description: &str,
    tags: &str,
    picture: &AttachedFile,
    reason: &str,
) -> Result<(), DiscordError> {
    let path = format!("/guilds/{}/stickers", checked_id(guild_id)?);
    let form = Form::new()
        .text("name", name)
        .text("tags", tags)
        .text("description", description)
        .file("file", picture);
    change_with_files(Method::POST, &path, form, reason).await?;
    Ok(())
}
