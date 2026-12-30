//! What a configuration looks at in a message.
use runique::prelude::DateTime;
use twilight_model::{
    channel::{Attachment, message::Embed},
    gateway::payload::incoming::MessageCreate,
};

use guild_channels::threads::auto_threads::applied::Facts;

/// Files Discord may not say the kind of.
const MEDIA_ENDINGS: [&str; 10] = [
    "png", "jpg", "jpeg", "gif", "webp", "avif", "mp4", "mov", "webm", "mkv",
];

/// `content` is its text, as [`super::clean_content`] writes it.
pub fn of(message: &MessageCreate, guild_id: &str, channel_name: &str, content: String) -> Facts {
    let author = &message.author;
    let member = message.member.as_ref();
    let names = [
        member.and_then(|member| member.nick.as_deref()),
        author.global_name.as_deref(),
    ];
    let shown = names.into_iter().flatten().find(|name| !name.is_empty());

    let mut role_ids = Vec::new();
    if let Some(member) = member {
        role_ids.extend(member.roles.iter().map(ToString::to_string));
        // The role everybody has, which Discord leaves out.
        role_ids.push(guild_id.to_string());
    }
    let files = message.attachments.iter().filter(|file| is_media(file));
    let embeds = message.embeds.iter().filter(|embed| shows_media(embed));
    let reference = message.reference.as_ref();
    let written_at = DateTime::from_timestamp(message.timestamp.as_secs(), 0).unwrap_or_default();
    Facts {
        content,
        author_id: author.id.to_string(),
        author_name: shown.unwrap_or(&author.name).to_string(),
        author_username: author.name.clone(),
        role_ids,
        is_bot: author.bot,
        is_webhook: message.webhook_id.is_some(),
        is_reply: reference.is_some_and(|reference| reference.message_id.is_some()),
        attachments: message.attachments.len(),
        media: files.count() + embeds.count() + message.sticker_items.len(),
        embed_title: message.embeds.first().map(title_of).unwrap_or_default(),
        channel_name: channel_name.to_string(),
        created_at: written_at.naive_utc(),
    }
}

fn is_media(file: &Attachment) -> bool {
    let kind = file.content_type.as_deref().unwrap_or_default();
    let ending = file.filename.rsplit_once('.').map(|(_, ending)| ending);
    let has_ending = |ending: &str| {
        let mut known = MEDIA_ENDINGS.iter();
        known.any(|known| ending.eq_ignore_ascii_case(known))
    };
    kind.starts_with("image/") || kind.starts_with("video/") || ending.is_some_and(has_ending)
}

fn shows_media(embed: &Embed) -> bool {
    embed.image.is_some()
        || embed.video.is_some()
        || embed.thumbnail.is_some()
        || matches!(embed.kind.as_str(), "image" | "video" | "gifv")
}

fn title_of(embed: &Embed) -> String {
    let author = embed.author.as_ref().map(|author| author.name.as_str());
    let said = [embed.title.as_deref(), embed.description.as_deref(), author];
    let mut said = said.into_iter().flatten();
    said.find(|text| !text.is_empty())
        .unwrap_or_default()
        .to_string()
}
