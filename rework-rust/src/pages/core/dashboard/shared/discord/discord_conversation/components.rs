//! The components of a message: its texts, its buttons and its galleries.
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use super::{
    api_messages::{ApiAttachment, ApiEmoji},
    attachments::{Media, Reaction, ShownFile, download_label, emoji_of, is_link, kind_of},
};
use crate::dashboard::shared::discord::discord_text::Piece;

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
        9 => {
            let accessory = &component["accessory"];
            let (thumbnail, button) = match kind(accessory) {
                11 => (
                    Some(media_of(
                        &accessory["media"],
                        attachments,
                        &accessory["description"],
                        &accessory["spoiler"],
                    )?),
                    None,
                ),
                2 => (None, Some(button_of(accessory)?)),
                _ => return None,
            };
            let texts: Vec<Vec<Piece>> = component["components"]
                .as_array()?
                .iter()
                .filter(|child| kind(child) == 10)
                .filter_map(|child| Some(text(child["content"].as_str()?)))
                .collect();
            if texts.is_empty() {
                return None;
            }
            Part {
                kind: "section",
                texts,
                thumbnail,
                button,
                ..Part::default()
            }
        }
        12 => {
            let media: Vec<Media> = component["items"]
                .as_array()?
                .iter()
                .filter_map(|item| {
                    media_of(
                        &item["media"],
                        attachments,
                        &item["description"],
                        &item["spoiler"],
                    )
                })
                .collect();
            if media.is_empty() {
                return None;
            }
            Part {
                kind: "gallery",
                media,
                ..Part::default()
            }
        }
        13 => {
            let (url, attachment) = resolved(&component["file"], attachments)?;
            let name = component["name"]
                .as_str()
                .map(str::to_string)
                .or_else(|| attachment.map(|attachment| attachment.filename.clone()))
                .unwrap_or_else(|| "File".to_string());
            let size = component["size"]
                .as_u64()
                .or_else(|| attachment.and_then(|attachment| attachment.size));
            Part {
                kind: "file",
                file: Some(ShownFile {
                    label: download_label(&name),
                    name,
                    url,
                    size: size.map(|size| format!("{size} B")).unwrap_or_default(),
                    is_audio: false,
                }),
                ..Part::default()
            }
        }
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
        emoji: serde_json::from_value::<ApiEmoji>(button["emoji"].clone())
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
        .map(|attachment| attachment.url.clone())
        .into_iter()
        .chain([url.to_string(), string(&source["proxy_url"])])
        .chain(attachment.and_then(|attachment| attachment.proxy_url.clone()))
        .find(|address| is_link(address))?;
    Some((address, attachment))
}

fn media_of(
    source: &Value,
    attachments: &[ApiAttachment],
    description: &Value,
    spoiler: &Value,
) -> Option<Media> {
    let (url, attachment) = resolved(source, attachments)?;
    let name = attachment.map_or_else(
        || url.split(['?', '#']).next().unwrap_or_default().to_string(),
        |attachment| attachment.filename.clone(),
    );
    let content_type = source["content_type"]
        .as_str()
        .or_else(|| attachment.and_then(|attachment| attachment.content_type.as_deref()));
    let kind = kind_of(content_type, &name);
    if kind == "audio" || (kind == "file" && content_type.is_some()) {
        return None;
    }
    Some(Media {
        alt: description
            .as_str()
            .map(str::to_string)
            .or_else(|| attachment.and_then(|attachment| attachment.description.clone()))
            .unwrap_or_else(|| name.clone()),
        is_video: kind == "video",
        is_spoiler: spoiler.as_bool().unwrap_or(false) || name.starts_with("SPOILER_"),
        url,
    })
}
