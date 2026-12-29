//! The message as the page sends it, read and checked.
use runique::prelude::{serde_json::Value, *};

use super::refused;
use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::{Author, Embed, Message},
    },
    server_content::emojis::Emojis,
};
use base_security::node_base64::bytes_in;
use base_web::response::Failure;
use base_writing::sent_values::is_truthy;

/// The name of a banner drawn by the studio, once on Discord.
pub(super) const BANNER_FILE: &str = "banner.png";
const LARGEST_BANNER: usize = 8 * 1024 * 1024;
const PNG_START: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
const USUAL_COLOR: u32 = 0x58_65F2;

pub(super) struct SentMessage {
    pub channel_id: String,
    /// The one it is written over.
    pub message_id: Option<String>,
    pub message: Message,
}

pub(super) async fn message_in(sent: &Value) -> Result<SentMessage, Failure> {
    let channel_id = text_of(sent, "channelId");
    let content = text_of(sent, "content");
    let (Some(channel_id), true) = (channel_id, content.is_some() || is_truthy(&sent["embed"]))
    else {
        return Err(bad_request("api.embed_incomplete"));
    };
    let emojis = Emojis::of_discord().await;
    let mut message = Message {
        content: content.map(|content| emojis.draw(content)),
        ..Message::default()
    };
    if let Some(banner) = banner_in(&sent["embed"])? {
        message.files.push(banner);
    }
    message.embeds = embed_in(&sent["embed"], &emojis)?.into_iter().collect();
    if message.content.is_none() && message.embeds.is_empty() {
        return Err(bad_request("api.embed_empty"));
    }
    Ok(SentMessage {
        channel_id: channel_id.to_string(),
        message_id: text_of(sent, "messageId").map(str::to_string),
        message,
    })
}

/// The text `name`, `None` when it is empty.
fn text_of<'a>(sent: &'a Value, name: &str) -> Option<&'a str> {
    sent[name].as_str().filter(|text| !text.is_empty())
}

/// The image itself in place of its address: a banner of the studio.
fn banner_in(embed: &Value) -> Result<Option<AttachedFile>, Failure> {
    let Some(image) = image_itself(embed) else {
        return Ok(None);
    };
    let image = image
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(image);
    let content = bytes_in(image);
    if !content.starts_with(&PNG_START) || content.len() > LARGEST_BANNER {
        return Err(bad_request("api.embed_banner_invalid"));
    }
    Ok(Some(AttachedFile {
        name: BANNER_FILE.to_string(),
        content,
    }))
}

fn image_itself(embed: &Value) -> Option<&str> {
    text_of(embed, "imageUrl").filter(|image| image.starts_with("data:"))
}

/// `None` when nothing of it is written. The pictures beside the author and the footer
/// are left out: a container, which every embed of Kotbo becomes, has no place for them.
fn embed_in(sent: &Value, emojis: &Emojis) -> Result<Option<Embed>, Failure> {
    let drawn = |name: &str| text_of(sent, name).map(|text| emojis.draw(text));
    let address = |name: &str| text_of(sent, name).map(str::to_string);
    let image = match image_itself(sent) {
        Some(_) => Some(format!("attachment://{BANNER_FILE}")),
        None => address("imageUrl"),
    };
    let color = text_of(sent, "color").map(|color| {
        u32::from_str_radix(color.trim_start_matches('#'), 16)
            .ok()
            .filter(|color| *color <= 0xff_ffff)
            .ok_or_else(|| bad_request("api.payload_invalid"))
    });
    let color = color.transpose()?;
    let fields: Vec<(String, String, bool)> = sent["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|field| {
            let part = |name: &str| match text_of(field, name) {
                Some(text) => emojis.draw(text),
                None => "-".to_string(),
            };
            (part("name"), part("value"), is_truthy(&field["inline"]))
        })
        .collect();
    let embed = Embed {
        title: drawn("title").unwrap_or_default(),
        url: address("url"),
        author: drawn("authorName").map(|name| Author {
            name,
            url: address("authorUrl"),
        }),
        description: drawn("description"),
        color: color.unwrap_or(USUAL_COLOR),
        fields,
        footer: drawn("footerText"),
        thumbnail: address("thumbnailUrl"),
        image,
        ..Embed::default()
    };
    let is_written = color.is_some()
        || is_truthy(&sent["timestamp"])
        || embed.url.is_some()
        || embed.author.is_some()
        || !embed.title.is_empty()
        || embed.description.is_some()
        || !embed.fields.is_empty()
        || embed.footer.is_some()
        || embed.thumbnail.is_some()
        || embed.image.is_some();
    Ok(is_written.then_some(embed))
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}
