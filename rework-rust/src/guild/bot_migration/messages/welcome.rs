//! The last message by which another bot greeted somebody: a server that changed its words
//! last month wants the new ones.
use runique::{
    prelude::serde_json::Value,
    translation::{t, tf},
};

use super::{Reading, wording::text_of};
use crate::{
    findings::{Entity, Finding, Payload},
    patterns::{EXPIRING_PICTURE, MEMBER_MENTION, WELCOME_WORDS},
};
use base_discord::{requests::messages::Posted, server_content::server::Channel};
use base_writing::sent_values::{cut_text, length};

const LONGEST: usize = 1900;
const SHORTEST: usize = 3;

pub fn inspect(reading: &Reading<'_>, channel: &Channel, history: &[Posted]) -> Option<Finding> {
    let source = history
        .iter()
        .rfind(|message| reading.is_of_other_bot(message) && greets(message))?;
    let embed = source.embeds.first().unwrap_or(&Value::Null);
    let title = text_of(embed, "title");
    let title = if title.is_empty() {
        String::new()
    } else {
        format!("**{title}**")
    };
    // Discord shows the picture of an address left alone on its line.
    let picture = picture_of(source, embed).unwrap_or_default();
    let parts = [
        source.content.as_str(),
        &title,
        text_of(embed, "description"),
        picture,
    ];
    let parts: Vec<&str> = parts
        .into_iter()
        .filter(|part| !part.trim().is_empty())
        .collect();
    let message = reading.as_template(&parts.join("\n\n"));
    let message = cut_text(&message, LONGEST).to_string();
    if length(&message) < SHORTEST {
        return None;
    }
    let told = [&source.author.username, &channel.name];
    Some(Finding {
        key: "welcome.message".to_string(),
        feature: "welcome",
        title: t("api.migration_welcome_title").into_owned(),
        detail: tf("api.migration_welcome_detail", &told),
        action: Some(tf("api.migration_welcome_action", &[&channel.name])),
        entities: vec![Entity::from(channel)],
        payload: Some(Payload::Welcome {
            channel_id: channel.id.clone(),
            message,
        }),
        work: None,
    })
}

/// A greeting names who it greets; a notice pinned there doesn't.
fn greets(message: &Posted) -> bool {
    let embed = message.embeds.first().unwrap_or(&Value::Null);
    MEMBER_MENTION.is_match(&message.content)
        || WELCOME_WORDS.is_match(&message.content)
        || WELCOME_WORDS.is_match(text_of(embed, "description"))
}

/// Not a file Discord keeps: its address would be dead the next day.
fn picture_of<'a>(message: &'a Posted, embed: &'a Value) -> Option<&'a str> {
    let is_picture = |kind: &Option<String>| {
        kind.as_deref()
            .is_some_and(|kind| kind.starts_with("image/"))
    };
    let mut files = message.attachments.iter();
    let picture = embed["image"]["url"].as_str().or_else(|| {
        let file = files.find(|file| is_picture(&file.content_type))?;
        Some(file.url.as_str())
    })?;
    (!EXPIRING_PICTURE.is_match(picture)).then_some(picture)
}
