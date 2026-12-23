//! A Discord conversation as the bot keeps it (a ticket, a transcript): the
//! messages in the format of Discord's API, the names of their mentions and
//! the authors as they were. Drawn by `components/discord/conversation.html` the
//! way @arcscord/discord-ui draws it in the Svelte dashboard.
use chrono::{Datelike, NaiveDate};
use chrono_tz::Tz;
use runique::prelude::serde_json::{self, Value};
use runique::{prelude::*, translation::current_lang};

use super::{
    discord_text::{Piece, pieces_naming},
    translated_texts::{number, text_with},
};
use crate::pages::dashboard::staff::planning::clock::{day_of_month, short_day};

const CDN: &str = "https://cdn.discordapp.com";
/// `MessageType`: an answer to a message, a slash command.
const REPLY: u8 = 19;
const SLASH_COMMAND: u8 = 20;
/// `MessageFlags`.
const SUPPRESS_EMBEDS: u64 = 1 << 2;
const COMPONENTS_V2: u64 = 1 << 15;
/// `UserFlags::VerifiedBot`.
const VERIFIED_BOT: u64 = 1 << 16;
/// The colours of an avatar without its image, as @arcscord picks them.
const BACKGROUNDS: [&str; 6] = [
    "#5865f2", "#3b8066", "#a94c70", "#98601d", "#6955a4", "#337c96",
];

/// What the bot sends: `{ messages, entities, authors }`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Conversation {
    pub messages: Vec<ApiMessage>,
    entities: Entities,
    authors: HashMap<String, KeptAuthor>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Entities {
    users: HashMap<String, Named>,
    roles: HashMap<String, Named>,
    channels: HashMap<String, Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

/// An author as they were shown when the messages were kept.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct KeptAuthor {
    display_name: String,
    avatar_url: String,
    color: Option<String>,
    bot: bool,
    verified: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ApiMessage {
    pub id: String,
    #[serde(rename = "type")]
    kind: u8,
    pub author: ApiUser,
    pub content: String,
    timestamp: Option<DateTime<Utc>>,
    edited_timestamp: Option<String>,
    guild_id: Option<String>,
    flags: u64,
    member: Option<ApiMember>,
    pub embeds: Vec<ApiEmbed>,
    attachments: Vec<ApiAttachment>,
    components: Vec<Value>,
    sticker_items: Vec<ApiSticker>,
    reactions: Vec<ApiReaction>,
    message_reference: Option<Value>,
    /// Absent when unknown, `null` when it was deleted.
    #[serde(deserialize_with = "present")]
    referenced_message: Option<Option<Box<ApiMessage>>>,
    interaction: Option<ApiInteraction>,
}

/// Tells a `null` from a missing field.
fn present<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: runique::serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ApiUser {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    avatar: Option<String>,
    discriminator: Option<String>,
    bot: bool,
    public_flags: Option<u64>,
    flags: Option<u64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiMember {
    nick: Option<String>,
    avatar: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ApiEmbed {
    pub title: Option<String>,
    pub description: Option<String>,
    url: Option<String>,
    color: Option<u32>,
    timestamp: Option<DateTime<Utc>>,
    author: Option<ApiEmbedAuthor>,
    footer: Option<ApiEmbedFooter>,
    fields: Vec<ApiField>,
    image: Option<ApiImage>,
    thumbnail: Option<ApiImage>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiEmbedAuthor {
    name: String,
    url: Option<String>,
    icon_url: Option<String>,
    proxy_icon_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiEmbedFooter {
    text: String,
    icon_url: Option<String>,
    proxy_icon_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiField {
    name: String,
    value: String,
    inline: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiImage {
    url: String,
    proxy_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiAttachment {
    id: String,
    filename: String,
    description: Option<String>,
    content_type: Option<String>,
    size: Option<u64>,
    url: String,
    proxy_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiSticker {
    id: String,
    name: String,
    format_type: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiReaction {
    count: i64,
    emoji: ApiEmoji,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiEmoji {
    id: Option<String>,
    name: Option<String>,
    animated: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiInteraction {
    name: String,
    user: ApiUser,
}

/// A message as `discord_conversation` draws it.
#[derive(Serialize)]
pub struct ShownMessage {
    id: String,
    /// `2026-12-21`, where the server is.
    day: String,
    /// `21 décembre 2026`, above the first message of the day.
    day_label: String,
    is_new_day: bool,
    author: ShownAuthor,
    time: String,
    iso: String,
    is_edited: bool,
    reply: Option<Reply>,
    text: Vec<Piece>,
    /// The body of a message made of components (V2), in place of its text.
    parts: Vec<Part>,
    media: Vec<Media>,
    files: Vec<ShownFile>,
    stickers: Vec<Sticker>,
    embeds: Vec<Embed>,
    /// The rows of buttons under a message.
    rows: Vec<Part>,
    reactions: Vec<Reaction>,
    /// What the search of the reader reads: its text, the titles and
    /// descriptions of its embeds.
    searched: String,
}

#[derive(Serialize)]
pub struct ShownAuthor {
    pub id: String,
    pub name: String,
    avatar_url: String,
    initial: String,
    background: &'static str,
    color: Option<String>,
    is_bot: bool,
    is_verified: bool,
}

#[derive(Serialize)]
struct Reply {
    /// `message`, `command` or `gone`.
    kind: &'static str,
    author: Option<ShownAuthor>,
    content: String,
    command: String,
}

#[derive(Serialize)]
struct Embed {
    color: Option<String>,
    author: Option<EmbedAuthor>,
    title: Vec<Piece>,
    url: Option<String>,
    description: Vec<Piece>,
    fields: Vec<EmbedField>,
    thumbnail: Option<String>,
    image: Option<String>,
    footer: String,
    footer_icon: Option<String>,
    time: String,
}

#[derive(Serialize)]
struct EmbedAuthor {
    name: String,
    url: Option<String>,
    icon: Option<String>,
}

#[derive(Serialize)]
struct EmbedField {
    name: Vec<Piece>,
    value: Vec<Piece>,
    is_inline: bool,
}

#[derive(Serialize)]
struct Media {
    url: String,
    alt: String,
    is_video: bool,
    is_spoiler: bool,
}

#[derive(Serialize)]
struct ShownFile {
    /// `Télécharger {name}`.
    label: String,
    name: String,
    url: String,
    size: String,
    is_audio: bool,
}

#[derive(Serialize)]
struct Sticker {
    name: String,
    url: String,
}

#[derive(Serialize)]
struct Reaction {
    name: String,
    image: Option<String>,
    count: String,
}

/// A component of a message: `text`, `separator`, `section`, `gallery`,
/// `file`, `buttons`, `select` or `container`, which holds the others.
#[derive(Serialize, Default)]
struct Part {
    kind: &'static str,
    text: Vec<Piece>,
    texts: Vec<Vec<Piece>>,
    thumbnail: Option<Media>,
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

impl Conversation {
    /// The messages in their order, their days and times where the server is.
    pub fn shown(&self, zone: &Tz) -> Vec<ShownMessage> {
        let names = self.names();
        let mut last_day = String::new();
        self.messages
            .iter()
            .map(|message| {
                let mut shown = self.show(message, &names, zone);
                shown.is_new_day = !shown.day.is_empty() && shown.day != last_day;
                last_day.clone_from(&shown.day);
                shown
            })
            .collect()
    }

    /// The name of each mention, as Discord writes it.
    fn names(&self) -> HashMap<String, String> {
        let users = self.entities.users.iter().chain(&self.entities.roles);
        users
            .map(|(id, named)| (id.clone(), format!("@{}", named.name)))
            .chain(
                self.entities
                    .channels
                    .iter()
                    .map(|(id, named)| (id.clone(), format!("#{}", named.name))),
            )
            .collect()
    }

    /// The author of a message, as they were then when the bot kept it.
    pub fn author_of(&self, message: &ApiMessage) -> ShownAuthor {
        let mut author = author_of(&message.author);
        if let Some(nick) = message
            .member
            .as_ref()
            .and_then(|member| member.nick.clone())
        {
            author.name = nick;
        }
        if let (Some(guild), Some(hash)) = (
            &message.guild_id,
            message
                .member
                .as_ref()
                .and_then(|member| member.avatar.as_ref()),
        ) {
            author.avatar_url = format!(
                "{CDN}/guilds/{guild}/users/{}/avatars/{hash}.{}",
                author.id,
                image_format(hash)
            );
        }
        self.kept(author)
    }

    fn kept(&self, mut author: ShownAuthor) -> ShownAuthor {
        if let Some(kept) = self.authors.get(&author.id) {
            if !kept.display_name.is_empty() {
                author.name.clone_from(&kept.display_name);
            }
            if !kept.avatar_url.is_empty() {
                author.avatar_url.clone_from(&kept.avatar_url);
            }
            author.is_bot = kept.bot;
            author.is_verified = kept.verified;
            if kept.color.is_some() {
                author.color.clone_from(&kept.color);
            }
        }
        author.initial = initial(&author.name);
        author
    }

    fn show(
        &self,
        message: &ApiMessage,
        names: &HashMap<String, String>,
        zone: &Tz,
    ) -> ShownMessage {
        let text = |text: &str| pieces_naming(text, names);
        let local = message.timestamp.map(|time| time.with_timezone(zone));
        let attachments = &message.attachments;
        let is_v2 = message.flags & COMPONENTS_V2 != 0;
        let embeds: Vec<Embed> = if is_v2 || message.flags & SUPPRESS_EMBEDS != 0 {
            Vec::new()
        } else {
            message
                .embeds
                .iter()
                .map(|embed| embed_of(embed, &text, zone))
                .collect()
        };
        // An image of an embed isn't shown twice.
        let in_embeds: Vec<&str> = embeds
            .iter()
            .flat_map(|embed| [&embed.image, &embed.thumbnail, &embed.footer_icon])
            .filter_map(|url| url.as_deref().map(attachment_key))
            .collect();
        let mut media = Vec::new();
        let mut files = Vec::new();
        for attachment in attachments.iter().filter(|_| !is_v2) {
            let key = attachment_key(&attachment.url);
            if in_embeds.contains(&key) {
                continue;
            }
            match kind_of(attachment.content_type.as_deref(), &attachment.filename) {
                kind @ ("image" | "video") => media.push(Media {
                    url: attachment.url.clone(),
                    alt: attachment
                        .description
                        .clone()
                        .unwrap_or_else(|| attachment.filename.clone()),
                    is_video: kind == "video",
                    is_spoiler: attachment.filename.starts_with("SPOILER_"),
                }),
                kind => files.push(file_of(attachment, kind == "audio")),
            }
        }
        ShownMessage {
            id: message.id.clone(),
            day: local
                .map(|time| time.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            day_label: local
                .map(|time| long_date(time.date_naive()))
                .unwrap_or_default(),
            is_new_day: false,
            author: self.author_of(message),
            time: local.map(|time| moment(&time)).unwrap_or_default(),
            iso: message
                .timestamp
                .map(|time| time.to_rfc3339())
                .unwrap_or_default(),
            is_edited: message.edited_timestamp.is_some(),
            reply: self.reply_of(message),
            text: if is_v2 {
                Vec::new()
            } else {
                text(&message.content)
            },
            parts: if is_v2 {
                message
                    .components
                    .iter()
                    .filter_map(|component| part_of(component, attachments, &text, true))
                    .collect()
            } else {
                Vec::new()
            },
            media,
            files,
            stickers: message
                .sticker_items
                .iter()
                .filter_map(sticker_of)
                .collect(),
            embeds,
            rows: if is_v2 {
                Vec::new()
            } else {
                message
                    .components
                    .iter()
                    .filter(|component| kind(component) == 1)
                    .filter_map(|component| part_of(component, attachments, &text, false))
                    .collect()
            },
            reactions: message
                .reactions
                .iter()
                .filter(|reaction| reaction.count > 0)
                .filter_map(|reaction| {
                    let mut shown = emoji_of(&reaction.emoji)?;
                    shown.count = number(reaction.count);
                    Some(shown)
                })
                .collect(),
            searched: searched_text(message).to_lowercase(),
        }
    }

    fn reply_of(&self, message: &ApiMessage) -> Option<Reply> {
        match message.kind {
            REPLY => match &message.referenced_message {
                Some(Some(quoted)) => Some(Reply {
                    kind: "message",
                    author: Some(self.author_of(quoted)),
                    content: quoted.content.clone(),
                    command: String::new(),
                }),
                Some(None) if message.message_reference.is_some() => Some(Reply {
                    kind: "gone",
                    author: None,
                    content: String::new(),
                    command: String::new(),
                }),
                _ => None,
            },
            SLASH_COMMAND => message
                .interaction
                .as_ref()
                .filter(|used| !used.name.is_empty())
                .map(|used| Reply {
                    kind: "command",
                    author: Some(self.kept(author_of(&used.user))),
                    content: String::new(),
                    command: format!("/{}", used.name),
                }),
            _ => None,
        }
    }
}

/// What the search reads of a message: its text, the titles and descriptions
/// of its embeds.
pub fn searched_text(message: &ApiMessage) -> String {
    std::iter::once(message.content.as_str())
        .chain(message.embeds.iter().flat_map(|embed| {
            [embed.title.as_deref(), embed.description.as_deref()]
                .into_iter()
                .flatten()
        }))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The name a user shows, before the server's nickname.
pub fn user_name(user: &ApiUser) -> String {
    user.global_name
        .clone()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| user.username.clone())
}

fn author_of(user: &ApiUser) -> ShownAuthor {
    let flags = user.public_flags.or(user.flags).unwrap_or(0);
    let name = user_name(user);
    ShownAuthor {
        id: user.id.clone(),
        initial: initial(&name),
        name,
        avatar_url: avatar_of(user),
        background: BACKGROUNDS[avatar_hash(&user.id) % BACKGROUNDS.len()],
        color: None,
        is_bot: user.bot,
        is_verified: flags & VERIFIED_BOT != 0,
    }
}

fn avatar_of(user: &ApiUser) -> String {
    if let Some(hash) = &user.avatar {
        return format!("{CDN}/avatars/{}/{hash}.{}", user.id, image_format(hash));
    }
    let index = match user.discriminator.as_deref() {
        Some(tag) if tag != "0" => tag.parse::<u64>().unwrap_or(0) % 5,
        _ => user.id.parse::<u64>().map_or(0, |id| (id >> 22) % 6),
    };
    format!("{CDN}/embed/avatars/{index}.png")
}

fn image_format(hash: &str) -> &'static str {
    if hash.starts_with("a_") {
        "gif"
    } else {
        "webp"
    }
}

/// As @arcscord picks the colour of an avatar without its image.
fn avatar_hash(id: &str) -> usize {
    id.chars().fold(0u32, |hash, character| {
        hash.wrapping_mul(31).wrapping_add(character as u32)
    }) as usize
}

fn initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map_or_else(|| "?".to_string(), |first| first.to_uppercase().collect())
}

/// `21 déc. 2026, 18:30`, or `Dec 21, 2026, 6:30 PM`.
fn moment(time: &DateTime<Tz>) -> String {
    let day = time.date_naive();
    if current_lang().code() == "fr" {
        format!(
            "{} {}, {}",
            short_day(day),
            day.year(),
            time.format("%H:%M")
        )
    } else {
        format!(
            "{}, {}, {}",
            short_day(day),
            day.year(),
            time.format("%-I:%M %p")
        )
    }
}

/// `21 décembre 2026`, or `December 21, 2026`.
fn long_date(day: NaiveDate) -> String {
    if current_lang().code() == "fr" {
        format!("{} {}", day_of_month(day), day.year())
    } else {
        format!("{}, {}", day_of_month(day), day.year())
    }
}

fn embed_of(embed: &ApiEmbed, text: &impl Fn(&str) -> Vec<Piece>, zone: &Tz) -> Embed {
    let image = |image: &Option<ApiImage>| {
        image
            .as_ref()
            .map(|image| image.url.clone())
            .filter(|url| url.starts_with("https://"))
    };
    let icon = |url: &Option<String>, proxy: &Option<String>| {
        url.clone()
            .or_else(|| proxy.clone())
            .filter(|url| url.starts_with("https://"))
    };
    Embed {
        color: embed.color.map(|color| format!("#{color:06x}")),
        author: embed.author.as_ref().map(|author| EmbedAuthor {
            name: author.name.clone(),
            url: author.url.clone().filter(|url| is_link(url)),
            icon: icon(&author.icon_url, &author.proxy_icon_url),
        }),
        title: embed.title.as_deref().map(text).unwrap_or_default(),
        url: embed.url.clone().filter(|url| is_link(url)),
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

fn is_link(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// The same attachment, whichever of Discord's hosts serves it.
fn attachment_key(url: &str) -> &str {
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
fn kind_of(content_type: Option<&str>, name: &str) -> &'static str {
    if let Some(mime) = content_type.and_then(|mime| mime.split(';').next()) {
        let mime = mime.trim().to_lowercase();
        for kind in ["image", "video", "audio"] {
            if mime.starts_with(&format!("{kind}/")) {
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

fn file_of(attachment: &ApiAttachment, is_audio: bool) -> ShownFile {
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

fn download_label(name: &str) -> String {
    text_with("dui_download_file", &[("name", name)])
}

fn sticker_of(sticker: &ApiSticker) -> Option<Sticker> {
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

fn emoji_of(emoji: &ApiEmoji) -> Option<Reaction> {
    let name = emoji.name.clone().filter(|name| !name.is_empty());
    match &emoji.id {
        Some(id) => Some(Reaction {
            name: name.unwrap_or_else(|| "emoji".to_string()),
            image: Some(format!(
                "{CDN}/emojis/{id}.{}",
                if emoji.animated { "gif" } else { "webp" }
            )),
            count: String::new(),
        }),
        None => name.map(|name| Reaction {
            name,
            image: None,
            count: String::new(),
        }),
    }
}

fn kind(component: &Value) -> u64 {
    component["type"].as_u64().unwrap_or(0)
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// A component of Discord's API; `is_top` outside a container, where one may be.
fn part_of(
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
