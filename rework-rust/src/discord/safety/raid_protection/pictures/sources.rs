//! Where the pictures of a message are: its files, its embeds, its stickers, and those of
//! the messages it forwards, the easiest way to spread a scam without posting it again.
// Bot: visionService.ts, `collectImageSources`; scamFilterService.ts, `imageAttachmentsOf`.
use runique::prelude::HashSet;
use twilight_model::{
    channel::{
        Attachment,
        message::{
            Embed,
            sticker::{MessageSticker, StickerFormatType},
        },
    },
    gateway::payload::incoming::MessageCreate,
};

use guild_raid_protection::content::vision::handling::pictures::Source;

const MOST: usize = 8;
const MOST_FILES: usize = 5;
const EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "avif"];

/// All the pictures of the message, each once.
pub fn shown_in(message: &MessageCreate) -> Vec<Source> {
    let mut shown = shown_by(&message.attachments, &message.embeds);
    for forwarded in &message.message_snapshots {
        let forwarded = &forwarded.message;
        shown.extend(shown_by(&forwarded.attachments, &forwarded.embeds));
    }
    shown.extend(message.sticker_items.iter().filter_map(of_sticker));
    let mut seen = HashSet::new();
    shown.retain(|source| seen.insert(source.url.clone()));
    shown.truncate(MOST);
    shown
}

/// The pictures attached to the message itself.
pub fn attached_to(message: &MessageCreate) -> Vec<Source> {
    let files = message.attachments.iter().filter(|file| is_picture(file));
    files.take(MOST_FILES).map(of_file).collect()
}

fn shown_by(files: &[Attachment], embeds: &[Embed]) -> Vec<Source> {
    let files = files.iter();
    let files = files.filter(|file| is_picture(file) || is_named_as_one(&file.filename));
    let mut shown: Vec<Source> = files.map(of_file).collect();
    for embed in embeds {
        // The copy Discord serves stays when the site takes its own away.
        let image = embed.image.as_ref();
        let image = image.map(|image| image.proxy_url.as_ref().unwrap_or(&image.url));
        let thumbnail = embed.thumbnail.as_ref();
        let thumbnail = thumbnail.map(|one| one.proxy_url.as_ref().unwrap_or(&one.url));
        for (url, name) in [(image, "embed-image"), (thumbnail, "embed-thumbnail")] {
            shown.extend(url.filter(|url| !url.is_empty()).map(|url| Source {
                url: url.clone(),
                name: name.to_string(),
            }));
        }
    }
    shown
}

fn of_file(file: &Attachment) -> Source {
    Source {
        url: file.url.clone(),
        name: file.filename.clone(),
    }
}

fn is_picture(file: &Attachment) -> bool {
    let kind = file.content_type.as_deref();
    kind.is_some_and(|kind| kind.starts_with("image/"))
}

fn is_named_as_one(name: &str) -> bool {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    extension.is_some_and(|extension| {
        let mut known = EXTENSIONS.iter();
        known.any(|known| extension.eq_ignore_ascii_case(known))
    })
}

/// `None` for an animation drawn by the application: it isn't a picture.
fn of_sticker(sticker: &MessageSticker) -> Option<Source> {
    let id = sticker.id;
    let url = match sticker.format_type {
        StickerFormatType::Lottie => return None,
        StickerFormatType::Gif => format!("https://media.discordapp.net/stickers/{id}.gif"),
        _ => format!("https://cdn.discordapp.com/stickers/{id}.png"),
    };
    let name = format!("sticker-{}", sticker.name);
    Some(Source { url, name })
}
