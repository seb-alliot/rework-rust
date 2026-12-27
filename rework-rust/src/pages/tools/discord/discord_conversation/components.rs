//! The components of a message: its texts, its buttons and its galleries.
use runique::prelude::{serde_json::Value, *};

use super::{
    api_messages::{ApiAttachment, ApiEmoji},
    attachments::{Media, Reaction, ShownFile, download_label, emoji_of, is_link, kind_of},
};
use crate::discord::discord_text::Piece;

/// A component of a message: `text`, `separator`, `section`, `gallery`,
/// `file`, `buttons`, `select` or `container`, which holds the others.
#[derive(Serialize, Default)]
pub(super) struct Part {
    pub(super) kind: &'static str,
    pub(super) text: Vec<Piece>,
    texts: Vec<Vec<Piece>>,
    pub(super) thumbnail: Option<Media>,
    button: Option<Button>,
    media: Vec<Media>,
    file: Option<ShownFile>,
    buttons: Vec<Button>,
    placeholder: String,
    is_large: bool,
    has_divider: bool,
    accent: Option<String>,
    is_spoiler: bool,
    parts: Vec<Part>,
}

#[derive(Serialize)]
struct Button {
    label: String,
    /// `primary`, `secondary`, `success`, `danger`, `link` or `premium`.
    style: &'static str,
    url: Option<String>,
    emoji: Option<Reaction>,
    is_disabled: bool,
}

pub(super) fn kind(component: &Value) -> u64 {
    component["type"].as_u64().unwrap_or(0)
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// A component of Discord's API; `is_top` outside a container, where one may be.
pub(super) fn part_of(
    component: &Value,
    attachments: &[ApiAttachment],
    text: &impl Fn(&str) -> Vec<Piece>,
    is_top: bool,
) -> Option<Part> {
    let part = match kind(component) {
        1 => row_of(component)?,
        10 => Part {
            kind: "text",
            text: text(component["content"].as_str()?),
            ..Part::default()
        },
        14 => Part {
            kind: "separator",
            has_divider: component["divider"].as_bool().unwrap_or(true),
            is_large: component["spacing"].as_u64() == Some(2),
            ..Part::default()
        },
        9 => section_of(component, attachments, text)?,
        12 => gallery_of(component, attachments)?,
        13 => Part {
            kind: "file",
            file: Some(shown_file(component, attachments)?),
            ..Part::default()
        },
        17 if is_top => Part {
            kind: "container",
            accent: component["accent_color"]
                .as_u64()
                .map(|color| format!("#{color:06x}")),
            is_spoiler: component["spoiler"].as_bool().unwrap_or(false),
            parts: component["components"]
                .as_array()
                .map(|children| {
                    children
                        .iter()
                        .filter_map(|child| part_of(child, attachments, text, false))
                        .collect()
                })
                .unwrap_or_default(),
            ..Part::default()
        },
        _ => return None,
    };
    Some(part)
}

/// Texts beside an image or a button.
fn section_of(
    section: &Value,
    attachments: &[ApiAttachment],
    text: &impl Fn(&str) -> Vec<Piece>,
) -> Option<Part> {
    let accessory = &section["accessory"];
    let (thumbnail, button) = match kind(accessory) {
        11 => (Some(media_of(accessory, attachments)?), None),
        2 => (None, Some(button_of(accessory)?)),
        _ => return None,
    };
    let texts: Vec<Vec<Piece>> = section["components"]
        .as_array()?
        .iter()
        .filter(|child| kind(child) == 10)
        .filter_map(|child| Some(text(child["content"].as_str()?)))
        .collect();
    (!texts.is_empty()).then(|| Part {
        kind: "section",
        texts,
        thumbnail,
        button,
        ..Part::default()
    })
}

fn gallery_of(gallery: &Value, attachments: &[ApiAttachment]) -> Option<Part> {
    let media: Vec<Media> = gallery["items"]
        .as_array()?
        .iter()
        .filter_map(|item| media_of(item, attachments))
        .collect();
    (!media.is_empty()).then(|| Part {
        kind: "gallery",
        media,
        ..Part::default()
    })
}

fn shown_file(component: &Value, attachments: &[ApiAttachment]) -> Option<ShownFile> {
    let (url, attachment) = resolved(&component["file"], attachments)?;
    let name = component["name"]
        .as_str()
        .or_else(|| attachment.map(|attachment| attachment.filename.as_str()))
        .unwrap_or("File")
        .to_string();
    let size = component["size"]
        .as_u64()
        .or_else(|| attachment.and_then(|attachment| attachment.size));
    Some(ShownFile {
        label: download_label(&name),
        name,
        url,
        size: size.map(|size| format!("{size} B")).unwrap_or_default(),
        is_audio: false,
    })
}

/// A row of buttons, or its menu.
fn row_of(row: &Value) -> Option<Part> {
    let children = row["components"].as_array()?;
    if let Some(menu) = children.iter().find(|child| kind(child) != 2) {
        let chosen = menu["options"].as_array().and_then(|options| {
            options
                .iter()
                .find(|option| option["default"].as_bool() == Some(true))
                .map(|option| string(&option["label"]))
        });
        return Some(Part {
            kind: "select",
            placeholder: chosen.unwrap_or_else(|| string(&menu["placeholder"])),
            ..Part::default()
        });
    }
    let buttons: Vec<Button> = children.iter().filter_map(button_of).collect();
    (!buttons.is_empty()).then(|| Part {
        kind: "buttons",
        buttons,
        ..Part::default()
    })
}

fn button_of(button: &Value) -> Option<Button> {
    let style = match button["style"].as_u64()? {
        1 => "primary",
        2 => "secondary",
        3 => "success",
        4 => "danger",
        5 => "link",
        6 => "premium",
        _ => return None,
    };
    Some(Button {
        label: if style == "premium" {
            "Premium".to_string()
        } else {
            string(&button["label"])
        },
        style,
        url: button["url"]
            .as_str()
            .filter(|url| is_link(url))
            .map(str::to_string),
        emoji: ApiEmoji::deserialize(&button["emoji"])
            .ok()
            .and_then(|emoji| emoji_of(&emoji)),
        is_disabled: button["disabled"].as_bool().unwrap_or(false),
    })
}

/// The address of a media of a component, maybe one of the message's files.
fn resolved<'a>(
    source: &Value,
    attachments: &'a [ApiAttachment],
) -> Option<(String, Option<&'a ApiAttachment>)> {
    let url = source["url"].as_str().unwrap_or_default();
    let filename = url.strip_prefix("attachment://");
    let attachment = source["attachment_id"]
        .as_str()
        .and_then(|id| attachments.iter().find(|attachment| attachment.id == id))
        .or_else(|| {
            filename.and_then(|name| {
                attachments
                    .iter()
                    .find(|attachment| attachment.filename == name)
            })
        });
    let address = attachment
        .map(|attachment| attachment.url.as_str())
        .into_iter()
        .chain([url, source["proxy_url"].as_str().unwrap_or_default()])
        .chain(attachment.and_then(|attachment| attachment.proxy_url.as_deref()))
        .find(|address| is_link(address))?;
    Some((address.to_string(), attachment))
}

/// The media of `holder`, with its description.
fn media_of(holder: &Value, attachments: &[ApiAttachment]) -> Option<Media> {
    let source = &holder["media"];
    let (url, attachment) = resolved(source, attachments)?;
    let name = attachment.map_or_else(
        || url.split(['?', '#']).next().unwrap_or_default(),
        |attachment| attachment.filename.as_str(),
    );
    let content_type = source["content_type"]
        .as_str()
        .or_else(|| attachment.and_then(|attachment| attachment.content_type.as_deref()));
    let kind = kind_of(content_type, name);
    if kind == "audio" || (kind == "file" && content_type.is_some()) {
        return None;
    }
    Some(Media {
        alt: holder["description"]
            .as_str()
            .or_else(|| attachment.and_then(|attachment| attachment.description.as_deref()))
            .unwrap_or(name)
            .to_string(),
        is_video: kind == "video",
        is_spoiler: holder["spoiler"].as_bool().unwrap_or(false) || name.starts_with("SPOILER_"),
        url,
    })
}
