//! A message as the search shows it: the names in place of the mentions.
// Bot: evidence.ts, `serializeEvidenceMessage`; transcriptService.ts,
// `resolveMentionsToText`, `embedToApiShape`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
};

use base_discord::server_content::expressions::Sticker;
use base_writing::format::iso_date;
use entities_measures::message_log;
use guild_moderation::bot_texts::said;

static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<(@&|@!?|#)([0-9]+)>").expect("the pattern is written here"));

/// The names of what the messages mention, as `transcript_writing::names_in` gives them.
pub(super) struct Names {
    pub known: Value,
    pub lang: Lang,
}

impl Names {
    fn written_in(&self, text: &str) -> String {
        let mut written = String::with_capacity(text.len());
        let mut end = 0;
        for found in MENTION.captures_iter(text) {
            let Some(whole) = found.get(0) else {
                continue;
            };
            let (sign, kind, unknown) = match &found[1] {
                "#" => ('#', "channels", "x6_transcript_unknown_channel"),
                "@&" => ('@', "roles", "x6_transcript_unknown_role"),
                _ => ('@', "users", "x6_transcript_unknown_user"),
            };
            written.push_str(&text[end..whole.start()]);
            written.push(sign);
            match self.known[kind][&found[2]]["name"].as_str() {
                Some(name) => written.push_str(name),
                None => written.push_str(&said(self.lang, unknown, &[])),
            }
            end = whole.end();
        }
        written.push_str(&text[end..]);
        written
    }

    pub(super) fn message(&self, message: &Value) -> Value {
        let list = |name: &str| message[name].as_array().into_iter().flatten();
        let files: Vec<Value> = list("attachments")
            .map(|file| {
                let kind = kind_of(file["content_type"].as_str());
                json!({
                    "url": file["url"],
                    "name": file["filename"],
                    "contentType": file["content_type"],
                    "kind": kind,
                    "size": file["size"],
                })
            })
            .collect();
        let stickers: Vec<Value> = list("sticker_items")
            .filter_map(|sticker| Sticker::deserialize(sticker).ok())
            .map(|sticker| {
                json!({ "id": sticker.id, "name": sticker.name, "url": sticker.address() })
            })
            .collect();
        let embeds: Vec<Value> = list("embeds").map(|embed| self.embed(embed)).collect();
        json!({
            "id": message["id"],
            "content": self.written_in(message["content"].as_str().unwrap_or_default()),
            "createdAt": message["timestamp"],
            "attachments": files,
            "stickers": stickers,
            "embeds": embeds,
        })
    }

    fn embed(&self, embed: &Value) -> Value {
        let color = embed["color"].as_u64();
        let fields = embed["fields"].as_array().into_iter().flatten();
        let fields: Vec<Value> = fields
            .map(|field| {
                json!({
                    "name": field["name"],
                    "value": self.written_in(field["value"].as_str().unwrap_or_default()),
                    "inline": field["inline"].as_bool().unwrap_or_default(),
                })
            })
            .collect();
        let description = embed["description"].as_str();
        json!({
            "color": color.map(|color| format!("#{color:06x}")),
            "authorName": embed["author"]["name"],
            "authorIconUrl": embed["author"]["icon_url"],
            "authorUrl": embed["author"]["url"],
            "title": embed["title"],
            "url": embed["url"],
            "description": description.map(|text| self.written_in(text)),
            "fields": fields,
            "thumbnailUrl": embed["thumbnail"]["url"],
            "imageUrl": embed["image"]["url"],
            "footerText": embed["footer"]["text"],
            "footerIconUrl": embed["footer"]["icon_url"],
        })
    }
}

/// A deleted message, from the journal of the messages.
pub(super) fn deleted(kept: &message_log::Model) -> Value {
    let files = kept.attachments.as_ref().and_then(Value::as_array);
    let files: Vec<Value> = files
        .into_iter()
        .flatten()
        .map(|file| {
            json!({
                "url": file["url"],
                "name": file["name"],
                "contentType": file["contentType"],
                "kind": kind_of(file["contentType"].as_str()),
                "size": 0,
            })
        })
        .collect();
    json!({
        "id": kept.message_id,
        "content": kept.content,
        "createdAt": iso_date(&kept.created_at),
        "deleted": true,
        "attachments": files,
        "stickers": [],
        "embeds": [],
    })
}

fn kind_of(content_type: Option<&str>) -> &'static str {
    match content_type {
        Some(kind) if kind.starts_with("image/") => "image",
        Some(kind) if kind.starts_with("video/") => "video",
        _ => "file",
    }
}
