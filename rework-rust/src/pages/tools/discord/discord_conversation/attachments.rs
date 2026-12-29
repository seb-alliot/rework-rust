//! What comes with a message: embeds, files, stickers and reactions.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    api_messages::{ApiAttachment, ApiEmbed, ApiEmoji, ApiImage, ApiSticker},
    authors::CDN,
    moment,
};
use crate::{discord::discord_text::Piece, writing::translated_texts::text_with};

#[derive(Serialize)]
pub(super) struct Embed {
    pub(super) color: Option<String>,
    pub(super) author: Option<EmbedAuthor>,
    pub(super) title: Vec<Piece>,
    pub(super) url: Option<String>,
    pub(super) description: Vec<Piece>,
    fields: Vec<EmbedField>,
    pub(super) thumbnail: Option<String>,
    pub(super) image: Option<String>,
    footer: String,
    pub(super) footer_icon: Option<String>,
    time: String,
}

#[derive(Serialize)]
pub(super) struct EmbedAuthor {
    pub(super) name: String,
    pub(super) url: Option<String>,
    icon: Option<String>,
}

#[derive(Serialize)]
struct EmbedField {
    name: Vec<Piece>,
    value: Vec<Piece>,
    is_inline: bool,
}

#[derive(Serialize)]
pub(super) struct Media {
    pub(super) url: String,
    pub(super) alt: String,
    pub(super) is_video: bool,
    pub(super) is_spoiler: bool,
}

#[derive(Serialize)]
pub(super) struct ShownFile {
    /// `Télécharger {name}`.
    pub(super) label: String,
    pub(super) name: String,
    pub(super) url: String,
    pub(super) size: String,
    pub(super) is_audio: bool,
}

#[derive(Serialize)]
pub(super) struct Sticker {
    pub(super) name: String,
    pub(super) url: String,
}

#[derive(Serialize)]
pub(super) struct Reaction {
    pub(super) name: String,
    pub(super) image: Option<String>,
    pub(super) count: String,
}

pub(super) fn embed_of(embed: &ApiEmbed, text: &impl Fn(&str) -> Vec<Piece>, zone: &Tz) -> Embed {
    let image = |image: &Option<ApiImage>| {
        image
            .as_ref()
            .map(|image| image.url.as_str())
            .filter(|url| url.starts_with("https://"))
            .map(str::to_string)
    };
    let icon = |url: &Option<String>, proxy: &Option<String>| {
        url.as_deref()
            .or(proxy.as_deref())
            .filter(|url| url.starts_with("https://"))
            .map(str::to_string)
    };
    let link = |url: &Option<String>| {
        url.as_deref()
            .filter(|url| is_link(url))
            .map(str::to_string)
    };
    Embed {
        color: embed.color.map(|color| format!("#{color:06x}")),
        author: embed.author.as_ref().map(|author| EmbedAuthor {
            name: author.name.clone(),
            url: link(&author.url),
            icon: icon(&author.icon_url, &author.proxy_icon_url),
        }),
        title: embed.title.as_deref().map(text).unwrap_or_default(),
        url: link(&embed.url),
        description: embed.description.as_deref().map(text).unwrap_or_default(),
        fields: embed
            .fields
            .iter()
            .map(|field| EmbedField {
                name: text(&field.name),
                value: text(&field.value),
                is_inline: field.inline,
            })
            .collect(),
        thumbnail: image(&embed.thumbnail),
        image: image(&embed.image),
        footer: embed
            .footer
            .as_ref()
            .map(|footer| footer.text.clone())
            .unwrap_or_default(),
        footer_icon: embed
            .footer
            .as_ref()
            .and_then(|footer| icon(&footer.icon_url, &footer.proxy_icon_url)),
        time: embed
            .timestamp
            .map(|time| moment(&time.with_timezone(zone)))
            .unwrap_or_default(),
    }
}

pub(super) fn is_link(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// The same attachment, whichever of Discord's hosts serves it.
pub(super) fn attachment_key(url: &str) -> &str {
    ["https://cdn.discordapp.com", "https://media.discordapp.net"]
        .iter()
        .find_map(|host| url.strip_prefix(host))
        .filter(|path| {
            path.starts_with("/attachments/") || path.starts_with("/ephemeral-attachments/")
        })
        .map_or(url, |path| {
            // `/attachments/{channel}/{id}/`, without the file's name.
            let end = path
                .match_indices('/')
                .nth(3)
                .map_or(path.len(), |(at, _)| at);
            &path[..end]
        })
}

/// `image`, `video`, `audio` or `file`.
pub(super) fn kind_of(content_type: Option<&str>, name: &str) -> &'static str {
    if let Some(mime) = content_type.and_then(|mime| mime.split(';').next()) {
        let mime = mime.trim().to_lowercase();
        for kind in ["image", "video", "audio"] {
            if mime
                .strip_prefix(kind)
                .is_some_and(|rest| rest.starts_with('/'))
            {
                return kind;
            }
        }
        return "file";
    }
    let name = name.split(['?', '#']).next().unwrap_or(name).to_lowercase();
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    match extension {
        "avif" | "gif" | "jpg" | "jpeg" | "png" | "webp" | "svg" | "bmp" | "ico" => "image",
        "mp4" | "m4v" | "webm" | "mov" | "ogv" => "video",
        "mp3" | "m4a" | "aac" | "ogg" | "oga" | "opus" | "wav" | "flac" | "weba" => "audio",
        _ => "file",
    }
}

pub(super) fn file_of(attachment: &ApiAttachment, is_audio: bool) -> ShownFile {
    ShownFile {
        label: download_label(&attachment.filename),
        name: attachment.filename.clone(),
        url: attachment.url.clone(),
        size: attachment
            .size
            .map(|size| format!("{size} B"))
            .unwrap_or_default(),
        is_audio,
    }
}

pub(super) fn download_label(name: &str) -> String {
    text_with("dui_download_file", &[("name", name)])
}

pub(super) fn sticker_of(sticker: &ApiSticker) -> Option<Sticker> {
    // 3 is Lottie, which only Discord's player reads.
    let (host, extension) = match sticker.format_type {
        1 | 2 => (CDN, "png"),
        4 => ("https://media.discordapp.net", "gif"),
        _ => return None,
    };
    Some(Sticker {
        name: sticker.name.clone(),
        url: format!("{host}/stickers/{}.{extension}", sticker.id),
    })
}

pub(super) fn emoji_of(emoji: &ApiEmoji) -> Option<Reaction> {
    let name = emoji.name.as_deref().filter(|name| !name.is_empty());
    match &emoji.id {
        Some(id) => Some(Reaction {
            name: name.unwrap_or("emoji").to_string(),
            image: Some(format!(
                "{CDN}/emojis/{id}.{}",
                if emoji.animated { "gif" } else { "webp" }
            )),
            count: String::new(),
        }),
        None => name.map(|name| Reaction {
            name: name.to_string(),
            image: None,
            count: String::new(),
        }),
    }
}
