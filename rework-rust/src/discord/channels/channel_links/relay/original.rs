//! A message as it is before it goes over a bridge.
use runique::chrono::DateTime;
use twilight_model::{
    channel::{
        Attachment, Message,
        message::{MessageSnapshot, embed::Embed as SeenEmbed, sticker::MessageSticker},
    },
    util::Timestamp,
};

use base_discord::{
    requests::{
        attached_files::DistantFile,
        messages::{Author, Embed, Posted},
    },
    server_content::{expressions::Sticker, server},
};
use base_discord_people::identities::{IMAGES, image_format, usual_avatar};
use base_writing::format::iso_date;
use discord_shared::{
    messages::described::{AsDescribed, DescribedFile},
    screens::account_picture::AccountPicture,
};

#[derive(Clone)]
pub struct CarriedFile {
    pub file: DistantFile,
    pub is_picture: bool,
}

/// What a message holds, or another one forwarded in it.
#[derive(Default)]
pub struct Held {
    pub text: String,
    pub files: Vec<CarriedFile>,
    pub stickers: Vec<Sticker>,
    pub embeds: Vec<Embed>,
}

pub struct Original {
    pub author: String,
    /// The picture of its author.
    pub picture: String,
    pub server_name: String,
    /// In ISO 8601.
    pub written_at: String,
    pub own: Held,
    pub forwarded: Vec<Held>,
}

fn is_picture(kind: Option<&str>) -> bool {
    kind.is_some_and(|kind| kind.starts_with("image/"))
}

fn files_of(attachments: &[Attachment]) -> Vec<CarriedFile> {
    let carried = attachments.iter().map(|attachment| CarriedFile {
        file: attachment.distant(),
        is_picture: is_picture(attachment.content_type.as_deref()),
    });
    carried.collect()
}

fn stickers_of(stickers: &[MessageSticker]) -> Vec<Sticker> {
    let described = stickers.iter().filter_map(AsDescribed::as_described);
    described.collect()
}

pub fn iso_of(when: Timestamp) -> String {
    let when = DateTime::from_timestamp_micros(when.as_micros());
    when.map(|when| iso_date(&when.naive_utc()))
        .unwrap_or_default()
}

fn embed_of(seen: &SeenEmbed) -> Embed {
    let fields = seen.fields.iter();
    Embed {
        title: seen.title.clone().unwrap_or_default(),
        url: seen.url.clone(),
        author: seen.author.as_ref().map(|author| Author {
            name: author.name.clone(),
            url: author.url.clone(),
        }),
        description: seen.description.clone(),
        color: seen.color.unwrap_or_default(),
        fields: fields
            .map(|field| (field.name.clone(), field.value.clone(), field.inline))
            .collect(),
        footer: seen.footer.as_ref().map(|footer| footer.text.clone()),
        thumbnail: seen.thumbnail.as_ref().map(|picture| picture.url.clone()),
        image: seen.image.as_ref().map(|picture| picture.url.clone()),
        timestamp: seen.timestamp.map(iso_of).unwrap_or_default(),
    }
}

fn forwarded(snapshot: &MessageSnapshot) -> Held {
    let held = &snapshot.message;
    Held {
        text: held.content.clone(),
        files: files_of(&held.attachments),
        stickers: stickers_of(&held.sticker_items),
        embeds: held.embeds.iter().map(embed_of).collect(),
    }
}

/// The name of a server, its identifier when Discord doesn't tell.
pub async fn name_of(guild_id: &str) -> String {
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    server.map_or(guild_id, |server| &server.name).to_string()
}

pub fn author_of(message: &Message) -> &str {
    let author = &message.author;
    author.global_name.as_deref().unwrap_or(&author.name)
}

impl Original {
    pub async fn seen(message: &Message, guild_id: &str) -> Self {
        let chosen = message.member.as_ref().and_then(|member| member.avatar);
        let picture = match chosen {
            Some(hash) => {
                let (user_id, hash) = (message.author.id, hash.to_string());
                let kind = image_format(&hash);
                format!("{IMAGES}/guilds/{guild_id}/users/{user_id}/avatars/{hash}.{kind}")
            }
            None => message.author.picture(),
        };
        Self {
            author: author_of(message).to_string(),
            picture,
            server_name: name_of(guild_id).await,
            written_at: iso_of(message.timestamp),
            own: Held {
                text: message.content.clone(),
                files: files_of(&message.attachments),
                stickers: stickers_of(&message.sticker_items),
                // Those of an address in the text: the copy makes its own.
                embeds: Vec::new(),
            },
            forwarded: message.message_snapshots.iter().map(forwarded).collect(),
        }
    }

    /// The same, for a message read again.
    pub async fn read(message: Posted, guild_id: &str) -> Self {
        let author = message.author;
        let picture = match &author.avatar {
            Some(hash) => {
                let (id, kind) = (&author.id, image_format(hash));
                format!("{IMAGES}/avatars/{id}/{hash}.{kind}")
            }
            None => usual_avatar(&author.id),
        };
        let files = message.attachments.into_iter().map(|file| CarriedFile {
            is_picture: is_picture(file.content_type.as_deref()),
            file: DistantFile {
                name: file.filename,
                url: file.url,
                size: file.size,
            },
        });
        Self {
            author: author.global_name.unwrap_or(author.username),
            picture,
            server_name: name_of(guild_id).await,
            written_at: message.timestamp,
            own: Held {
                text: message.content,
                files: files.collect(),
                stickers: message.sticker_items,
                embeds: Vec::new(),
            },
            forwarded: Vec::new(),
        }
    }
}
