//! An example of a log as the bot writes it in each format:
//! `packages/shared/src/logEvents/render.ts`.
use runique::{
    chrono_tz::Tz,
    prelude::{
        serde_json::{Value, from_value, json},
        *,
    },
};

use tools::{
    discord::discord_conversation::{Conversation, ShownMessage},
    writing::translated_texts::{labeled, text},
};

const BOT_ID: &str = "log-preview-bot";
const BOT_NAME: &str = "Kotbo";
const BOT_AVATAR: &str = "/favicon.svg";
const COLOR: u32 = 0x00b2_3a2e;
/// A name of channel, the same in both languages.
const CHANNEL: &str = "#journal-staff";
/// The bot writes it in French whatever the language of the server.
const WRITTEN_BY: &str = "par";

/// The message alone, as `discord_conversation` takes them.
pub fn drawn(format: &str, zone: &Tz) -> Vec<ShownMessage> {
    let mut message = written(format);
    message["id"] = json!("log-preview");
    message["author"] = json!({ "id": BOT_ID, "username": BOT_NAME, "bot": true });
    message["timestamp"] = json!(Utc::now());
    let mut authors = json!({});
    authors[BOT_ID] = json!({ "displayName": BOT_NAME, "avatarUrl": BOT_AVATAR, "bot": true });
    from_value::<Conversation>(json!({ "messages": [message], "authors": authors }))
        .inspect_err(|cause| tracing::warn!(%cause, "aperçu d'un journal illisible"))
        .map(|conversation| conversation.shown(zone))
        .unwrap_or_default()
}

fn written(format: &str) -> Value {
    let title = text("lgs_prev_title");
    let author = text("lgs_prev_author");
    let description = text("lgs_prev_desc");
    let fields = [
        (text("lgs_prev_status"), text("lgs_prev_status_value")),
        (text("lgs_prev_duration"), text("lgs_prev_duration_value")),
        (text("lgs_prev_channel"), CHANNEL.to_string()),
    ];
    if format == "compact" {
        let parts = [
            format!("**{title}**"),
            format!("{WRITTEN_BY} {author}"),
            description,
        ];
        let fields = fields.map(|(name, value)| labeled(name, value));
        let parts = parts.iter().chain(&fields).map(|part| on_one_line(part));
        return json!({ "content": parts.collect::<Vec<_>>().join(" · ") });
    }
    let (description, fields) = if format == "framed" {
        let quoted = |value: &str| {
            let lines = value.split('\n').map(|line| format!("> {line}"));
            lines.collect::<Vec<_>>().join("\n")
        };
        let blocks = fields.map(|(name, value)| format!("**{name}**\n{}", quoted(&value)));
        (
            format!("{description}\n\n{}", blocks.join("\n\n")),
            Vec::new(),
        )
    } else {
        let fields =
            fields.map(|(name, value)| json!({ "name": name, "value": value, "inline": true }));
        (description, fields.to_vec())
    };
    json!({
        "embeds": [{
            "title": title,
            "author": { "name": author },
            "description": description,
            "color": COLOR,
            "fields": fields,
            "footer": { "text": BOT_NAME },
        }],
    })
}

fn on_one_line(part: &str) -> String {
    let lines = part.split('\n').map(str::trim);
    let lines = lines.filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join(" ")
}
