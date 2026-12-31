//! The copy of a message on the starboard: who wrote it, what it says and shows, its votes
//! and the way back to it. And what the dashboard keeps of the message.
// Bot: starboardService.ts, `buildHighlightPayload` and `messageSnapshot`.
use runique::{prelude::serde_json::Value, translation::Lang};

use crate::{
    configuration::kept_settings::KeptSettings,
    voting::{emojis, votes::Votes},
};
use base_discord::{
    requests::messages::{
        Author, Embed, Message, Posted,
        components::{Button, Component},
    },
    server_content::server,
};
use base_writing::{
    format::{filled, is_hex_color},
    sent_values::{cut_text, length},
};

const USUAL_COLOR: u32 = 0xf5c518;
const LONGEST_TEXT: usize = 4000;
const LONGEST_FIELD: usize = 1024;
const LONGEST_EXCERPT: usize = 300;
const MOST_IMAGES: usize = 4;
const MOST_FILES: usize = 5;
const IMAGE_ENDINGS: [&str; 6] = [".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif"];
/// The number Discord gives a message that answers another.
const ANSWER: u8 = 19;
/// The number of the animated stickers that aren't pictures.
const LOTTIE: u8 = 3;

pub(crate) fn address(guild_id: &str, channel_id: &str, message_id: &str) -> String {
    format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
}

pub(crate) async fn drawn(
    guild_id: &str,
    message: &Posted,
    settings: &KeptSettings,
    votes: Votes,
    lang: Lang,
) -> Message {
    let said = |name: &str| lang.get(&format!("bot.{name}")).into_owned();
    let jump = address(guild_id, &message.channel_id, &message.id);
    let color = color_of(&settings.embed_color);
    let mut images = images_of(message, "url").into_iter();

    let mut fields = Vec::new();
    if let Some(answered) = answered_by(message) {
        let author = author_name(guild_id, answered).await;
        let text = excerpt(answered).unwrap_or_else(|| said("starboard_reply_no_text"));
        let link = said("starboard_reply_link");
        let there = address(guild_id, &answered.channel_id, &answered.id);
        let name = filled(said("starboard_reply_field"), "author", &author);
        fields.push((name, field(&format!("{text}\n[{link}]({there})")), false));
    }
    let files = other_files(message);
    if !files.is_empty() {
        let name = said("starboard_attachments_field");
        fields.push((name, field(&files.join("\n")), false));
    }
    let footer = (!settings.downvote_emojis.is_empty()).then(|| {
        let footer = said("starboard_footer_votes");
        let footer = filled(footer, "up", &votes.up.to_string());
        filled(footer, "down", &votes.down.to_string())
    });
    let text = message.content.trim();
    let mut embeds = vec![Embed {
        url: Some(jump.clone()),
        author: Some(Author {
            name: author_name(guild_id, message).await,
            url: None,
        }),
        description: (!text.is_empty()).then(|| cut_text(text, LONGEST_TEXT).to_string()),
        color,
        fields,
        footer,
        image: images.next(),
        ..Embed::default()
    }];
    embeds.extend(images.map(|image| Embed {
        color,
        image: Some(image),
        ..Embed::default()
    }));

    let emoji = emojis::beside_score(guild_id, settings).await;
    let (score, channel_id) = (votes.score(), &message.channel_id);
    let button = Button::link(jump, said("starboard_jump_button"));
    Message {
        content: Some(format!("{emoji} **{score}** | <#{channel_id}>")),
        embeds,
        components: Some(vec![Component::buttons(vec![button])]),
        ..Message::default()
    }
}

fn color_of(saved: &str) -> u32 {
    let color = saved.strip_prefix('#').filter(|_| is_hex_color(saved));
    let color = color.and_then(|color| u32::from_str_radix(color, 16).ok());
    color.unwrap_or(USUAL_COLOR)
}

fn field(text: &str) -> String {
    cut_text(text, LONGEST_FIELD).to_string()
}

/// Without it, an answer out of its place often reads as a sentence about nothing.
fn answered_by(message: &Posted) -> Option<&Posted> {
    let answered = message.referenced_message.as_deref();
    answered.filter(|_| message.kind == ANSWER)
}

/// The name the server sees, else the one of the account.
async fn author_name(guild_id: &str, message: &Posted) -> String {
    let writer = &message.author;
    if message.webhook_id.is_none()
        && let Ok(asked) = server::member(guild_id, &writer.id).await
        && let Some(member) = (*asked).as_ref()
    {
        return member.shown_name().to_string();
    }
    let chosen = writer.global_name.as_ref().filter(|name| !name.is_empty());
    chosen.unwrap_or(&writer.username).clone()
}

fn is_image(kind: Option<&str>, url: &str) -> bool {
    let path = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    kind.is_some_and(|kind| kind.starts_with("image/"))
        || IMAGE_ENDINGS.iter().any(|ending| path.ends_with(ending))
}

/// The pictures of the message: its files, those of its links, its stickers. `address` is
/// what to read of the second: `url`, or `proxy_url` for the copy Discord serves.
fn images_of(message: &Posted, address: &str) -> Vec<String> {
    let files = message.attachments.iter();
    let files = files
        .filter(|file| is_image(file.content_type.as_deref(), &file.url))
        .map(|file| file.url.clone());
    let linked = message.embeds.iter().filter_map(|embed| {
        let of = |part: &str| embed.get(part)?.get(address).and_then(Value::as_str);
        let url = of("image").or_else(|| of("thumbnail"))?;
        (!url.is_empty()).then(|| url.to_string())
    });
    let stickers = message.sticker_items.iter();
    let stickers = stickers
        .filter(|sticker| sticker.format_type != LOTTIE)
        .map(|sticker| sticker.address());

    let mut images: Vec<String> = Vec::new();
    for image in files.chain(linked).chain(stickers) {
        if !images.contains(&image) {
            images.push(image);
        }
    }
    images.truncate(MOST_IMAGES);
    images
}

/// The files that aren't pictures, as links.
fn other_files(message: &Posted) -> Vec<String> {
    let files = message.attachments.iter();
    files
        .filter(|file| !is_image(file.content_type.as_deref(), &file.url))
        .map(|file| format!("[{}]({})", file.filename, file.url))
        .take(MOST_FILES)
        .collect()
}

/// The start of the text, for the gallery of the dashboard; `None` without a text.
pub(crate) fn excerpt(message: &Posted) -> Option<String> {
    let text = message.content.trim();
    if text.is_empty() {
        return None;
    }
    Some(if length(text) <= LONGEST_EXCERPT {
        text.to_string()
    } else {
        format!("{}…", cut_text(text, LONGEST_EXCERPT - 1))
    })
}

/// The picture of the gallery.
pub(crate) fn kept_image(message: &Posted) -> Option<String> {
    let mut images = images_of(message, "proxy_url").into_iter();
    images.find(|url| is_of_discord(url))
}

/// An image from elsewhere would give the reader's address away: the rule of
/// `packages/shared/src/starboard/policy.ts`.
fn is_of_discord(url: &str) -> bool {
    let after = url.strip_prefix("https://");
    let Some(host) = after.and_then(|rest| rest.split(['/', '?', '#']).next()) else {
        return false;
    };
    let numbered = host
        .strip_prefix("images-ext-")
        .and_then(|rest| rest.strip_suffix(".discordapp.net"));
    matches!(host, "cdn.discordapp.com" | "media.discordapp.net")
        || numbered.is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        })
}
