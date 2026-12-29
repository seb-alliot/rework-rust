//! What a transcript kept, as a webhook says it again.
// Bot: transcriptReader.ts, `loadTranscriptMessages`.
use runique::prelude::serde_json::{Map, Value, json};

use crate::records::transcript_reading::conversation;
use base_writing::sent_values::cut_text;
use entities_support::transcript;

/// What Discord takes in one message.
const MOST_EMBEDS: usize = 10;
const MOST_FIELDS: usize = 25;

const SECTION: u64 = 9;
const TEXT: u64 = 10;
const THUMBNAIL: u64 = 11;
const GALLERY: u64 = 12;
const CONTAINER: u64 = 17;

/// Takes the place of a text Discord refuses empty.
const NOTHING: &str = "\u{200b}";

pub(super) struct KeptMessage {
    /// Empty when nothing says who wrote it.
    pub name: String,
    pub avatar_url: Option<String>,
    pub content: String,
    /// As Discord takes them, the pictures among them.
    pub embeds: Vec<Value>,
}

/// The messages of the transcript, in order, whatever its format.
pub(super) fn of(transcript: &transcript::Model) -> Vec<KeptMessage> {
    let html = transcript.html.as_deref();
    let kept = conversation(&transcript.format, html, transcript.data.clone(), "");
    let messages = kept["messages"].as_array().into_iter().flatten();
    messages
        .map(|message| read(message, &kept["authors"]))
        .collect()
}

fn read(message: &Value, authors: &Value) -> KeptMessage {
    let author = &message["author"];
    let shown = author["id"]
        .as_str()
        .map_or(&Value::Null, |id| &authors[id]);
    let names = [
        &shown["displayName"],
        &author["global_name"],
        &author["username"],
    ];
    let name = names
        .into_iter()
        .find_map(Value::as_str)
        .unwrap_or_default();

    let mut parts = Parts::default();
    parts.embeds.extend(listed(message, "embeds").map(cleaned));
    parts.texts.extend(filled(&message["content"]));
    let pictures = listed(message, "attachments").filter(|file| {
        let kind = file["content_type"].as_str();
        kind.is_some_and(|kind| kind.starts_with("image/"))
    });
    parts
        .pictures
        .extend(pictures.filter_map(|file| filled(&file["url"])));
    for component in listed(message, "components") {
        parts.add(component);
    }

    let Parts {
        texts,
        mut embeds,
        pictures,
    } = parts;
    embeds.extend(
        pictures
            .iter()
            .map(|url| json!({ "image": { "url": url } })),
    );
    embeds.truncate(MOST_EMBEDS);
    KeptMessage {
        name: name.to_string(),
        avatar_url: filled(&shown["avatarUrl"]).map(str::to_string),
        content: texts.join("\n"),
        embeds,
    }
}

/// A message taken apart.
#[derive(Default)]
struct Parts<'a> {
    texts: Vec<&'a str>,
    embeds: Vec<Value>,
    pictures: Vec<&'a str>,
}

impl<'a> Parts<'a> {
    /// A container reads as an embed; what is out of one, as text and pictures.
    // Bot: transcriptReader.ts, `readComponents`.
    fn add(&mut self, component: &'a Value) {
        match component["type"].as_u64() {
            Some(CONTAINER) => {
                let mut inside = Inside::default();
                for part in listed(component, "components") {
                    inside.add(part);
                }
                let mut pictures = inside.pictures.into_iter();
                let mut embed = Map::new();
                if let Some(color) = component["accent_color"].as_u64() {
                    embed.insert("color".into(), json!(color));
                }
                if !inside.texts.is_empty() {
                    embed.insert("description".into(), json!(inside.texts.join("\n\n")));
                }
                if let Some(url) = inside.thumbnail {
                    embed.insert("thumbnail".into(), json!({ "url": url }));
                }
                if let Some(url) = pictures.next() {
                    embed.insert("image".into(), json!({ "url": url }));
                }
                self.embeds.push(cleaned(&Value::Object(embed)));
                self.pictures.extend(pictures);
            }
            Some(TEXT) => self.texts.extend(filled(&component["content"])),
            Some(GALLERY) => self.pictures.extend(gallery(component)),
            _ => {}
        }
    }
}

/// What a container holds.
#[derive(Default)]
struct Inside<'a> {
    texts: Vec<&'a str>,
    thumbnail: Option<&'a str>,
    pictures: Vec<&'a str>,
}

impl<'a> Inside<'a> {
    fn add(&mut self, part: &'a Value) {
        match part["type"].as_u64() {
            Some(TEXT) => self.texts.extend(filled(&part["content"])),
            Some(SECTION) => {
                for part in listed(part, "components") {
                    self.add(part);
                }
                let beside = &part["accessory"];
                if beside["type"] == THUMBNAIL
                    && let Some(url) = filled(&beside["media"]["url"])
                {
                    self.thumbnail = Some(url);
                }
            }
            Some(GALLERY) => self.pictures.extend(gallery(part)),
            _ => {}
        }
    }
}

fn gallery(part: &Value) -> impl Iterator<Item = &str> {
    listed(part, "items").filter_map(|item| filled(&item["media"]["url"]))
}

fn listed<'a>(value: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    value[name].as_array().into_iter().flatten()
}

fn filled(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.is_empty())
}

/// An embed with what a webhook may write again, at the lengths Discord takes.
fn cleaned(embed: &Value) -> Value {
    let mut kept = Map::new();
    if let Some(color) = embed["color"].as_u64() {
        kept.insert("color".into(), json!(color));
    }
    for (name, longest) in [("title", 256), ("url", usize::MAX), ("description", 4096)] {
        if let Some(text) = filled(&embed[name]) {
            kept.insert(name.into(), json!(cut_text(text, longest)));
        }
    }
    for (name, main, longest) in [("author", "name", 256), ("footer", "text", 2048)] {
        let Some(text) = filled(&embed[name][main]) else {
            continue;
        };
        let mut part = Map::new();
        part.insert(main.into(), json!(cut_text(text, longest)));
        for address in ["icon_url", "url"] {
            if let Some(url) = filled(&embed[name][address]) {
                part.insert(address.into(), json!(url));
            }
        }
        kept.insert(name.into(), Value::Object(part));
    }
    for name in ["thumbnail", "image"] {
        if let Some(url) = filled(&embed[name]["url"]) {
            kept.insert(name.into(), json!({ "url": url }));
        }
    }
    let fields = listed(embed, "fields").take(MOST_FIELDS).map(|field| {
        let text = |name: &str, longest: usize| {
            let text = filled(&field[name]).unwrap_or(NOTHING);
            cut_text(text, longest).to_string()
        };
        json!({
            "name": text("name", 256),
            "value": text("value", 1024),
            "inline": field["inline"].as_bool().unwrap_or(false),
        })
    });
    let fields: Vec<Value> = fields.collect();
    if !fields.is_empty() {
        kept.insert("fields".into(), Value::Array(fields));
    }
    Value::Object(kept)
}
