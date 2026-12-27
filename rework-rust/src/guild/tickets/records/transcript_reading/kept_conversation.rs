//! The conversation of a transcript, whatever its format.
use std::collections::HashMap;

use runique::prelude::serde_json::{Map, Value, json};

use crate::records::old_transcript_page::{self, OldMessage};

pub(super) const JSON_FORMAT: &str = "json";

pub(super) const HTML_FORMAT: &str = "html";

/// What a conversation is made of; a transcript keeps more than that.
const PARTS: [&str; 3] = ["messages", "entities", "authors"];

/// The conversation in the data of a transcript; `None` for an old one, or one that can't
/// be read.
fn in_data(format: &str, data: Option<Value>) -> Option<Map<String, Value>> {
    let Some(Value::Object(mut data)) = data.filter(|_| format == JSON_FORMAT) else {
        return None;
    };
    let can_be_read = data.get("version").and_then(Value::as_f64) == Some(1.0)
        && data.get("messages").is_some_and(Value::is_array);
    data.retain(|part, _| PARTS.contains(&part.as_str()));
    can_be_read.then_some(data)
}

/// An old transcript as a conversation. Its page keeps no identifier: each
/// name becomes an author of its own (1, 2…), and its pictures attachments.
fn old_conversation(messages: Vec<OldMessage>, fallback_date: &str) -> Value {
    let mut author_ids: HashMap<String, String> = HashMap::new();
    let mut authors = Map::new();
    let shown: Vec<Value> = messages
        .into_iter()
        .enumerate()
        .map(|(at, message)| {
            let author_id = match author_ids.get(&message.username) {
                Some(known) => known.clone(),
                None => {
                    // A number: the reader draws the usual avatar from it.
                    let new = (author_ids.len() + 1).to_string();
                    author_ids.insert(message.username.clone(), new.clone());
                    let author = json!({
                        "displayName": message.username,
                        "avatarUrl": message.avatar_url,
                        "bot": message.is_bot,
                        "verified": false,
                    });
                    authors.insert(new.clone(), author);
                    new
                }
            };
            let mut author = json!({
                "id": author_id,
                "username": message.username,
                "global_name": message.username,
                "discriminator": "0",
                "avatar": null,
            });
            if message.is_bot {
                author["bot"] = Value::Bool(true);
            }
            let attachments: Vec<Value> = message
                .image_urls
                .iter()
                .enumerate()
                .map(|(picture, address)| {
                    let without_query = address.split('?').next().unwrap_or_default();
                    let name = without_query.rsplit('/').next().unwrap_or_default();
                    json!({
                        "id": format!("transcript-{at}-{picture}"),
                        "filename": if name.is_empty() { "image.png" } else { name },
                        "url": address,
                        "proxy_url": address,
                        "size": 0,
                        "content_type": "image/png",
                    })
                })
                .collect();
            let mut shown = json!({
                "id": format!("transcript-{at}"),
                "channel_id": "transcript",
                "type": 0,
                "author": author,
                "content": message.content,
                "timestamp": message.created_at.as_deref().unwrap_or(fallback_date),
                "edited_timestamp": null,
                "tts": false,
                "mention_everyone": false,
                "mentions": [],
                "mention_roles": [],
                "attachments": attachments,
                "pinned": false,
            });
            shown["embeds"] = Value::Array(message.embeds);
            shown
        })
        .collect();
    json!({ "messages": shown, "entities": {}, "authors": authors })
}

/// The conversation of a transcript, whatever its format. `fallback_date`
/// dates the old messages whose date can't be read.
pub(crate) fn conversation(
    format: &str,
    html: Option<&str>,
    data: Option<Value>,
    fallback_date: &str,
) -> Value {
    if let Some(kept) = in_data(format, data) {
        return Value::Object(kept);
    }
    let messages = html
        .filter(|html| !html.is_empty())
        .map(old_transcript_page::messages_in)
        .unwrap_or_default();
    old_conversation(messages, fallback_date)
}
