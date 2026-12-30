//! What a message holds, told by figures: its kind, its style, its emojis, its stickers and
//! the sites it names (`messageContentAnalyzer.ts`). The same for a message just posted and
//! for one of long ago. Nothing of its text comes out.
use super::{
    links::{self, GifSource, Link},
    markdown,
    patterns::{ADDRESS, CALL, MENTION, SERVER_EMOJI, WRITTEN_EMOJI, is_space},
};
use crate::waiting::ContentDay;
use base_writing::sent_values::length;

/// Below, a message is short.
const SHORT: usize = 20;
/// Above, it is long.
const LONG: usize = 200;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StickerOrigin {
    Own,
    External,
    /// Given to everyone by Discord.
    Official,
}

pub struct UsedSticker {
    pub id: String,
    pub name: String,
    pub origin: StickerOrigin,
}

pub struct UsedEmoji {
    pub id: String,
    pub name: String,
    pub is_animated: bool,
    /// Of the server it was posted on.
    pub is_own: bool,
}

#[derive(Default)]
pub struct Attachment {
    pub name: String,
    pub content_type: String,
}

#[derive(Default)]
pub struct Posted<'a> {
    pub content: &'a str,
    pub attachments: Vec<Attachment>,
    pub stickers: Vec<UsedSticker>,
    pub is_voice: bool,
    pub has_poll: bool,
    pub is_forward: bool,
    pub is_reply: bool,
    pub is_in_thread: bool,
}

#[derive(Default)]
pub struct Analysis {
    pub counts: ContentDay,
    pub emojis: Vec<UsedEmoji>,
    /// Those anyone can write, without what only changes how they are drawn.
    pub written_emojis: Vec<String>,
    pub sites: Vec<String>,
    pub stickers: Vec<UsedSticker>,
}

/// `is_own_emoji` tells whether the emoji of this number is of the server.
pub fn analyse(posted: Posted<'_>, is_own_emoji: impl Fn(&str) -> bool) -> Analysis {
    let mut found = Analysis::default();
    found.counts.messages = 1;
    found.counts.style_thread = i32::from(posted.is_in_thread);
    // It shows what someone else wrote: nothing of it is the member's.
    if posted.is_forward {
        found.counts.type_forward = 1;
        return found;
    }
    let content = posted.content;

    found.emojis = SERVER_EMOJI
        .captures_iter(content)
        .map(|emoji| UsedEmoji {
            id: emoji[3].to_string(),
            name: emoji[2].to_string(),
            is_animated: &emoji[1] == "a",
            is_own: is_own_emoji(&emoji[3]),
        })
        .collect();
    let without_emojis = SERVER_EMOJI.replace_all(content, " ");
    let without_links = ADDRESS.replace_all(&without_emojis, " ");
    let without_links = MENTION.replace_all(&without_links, " ");
    found.written_emojis = WRITTEN_EMOJI
        .find_iter(&without_links)
        .map(|emoji| emoji.as_str().replace('\u{FE0F}', ""))
        .collect();
    count_emojis(&mut found);

    let mut gif = None;
    for address in ADDRESS.find_iter(&without_emojis) {
        match links::read(address.as_str()) {
            Some(Link::Gif(source)) => gif = gif.or(Some(source)),
            Some(Link::Site(site)) if !found.sites.contains(&site) => found.sites.push(site),
            _ => {}
        }
    }
    found.counts.with_link = i32::from(!found.sites.is_empty());
    if gif.is_none() && posted.attachments.iter().any(is_gif) {
        gif = Some(GifSource::Upload);
    }
    count_kind(&mut found.counts, &posted, gif);
    markdown::count_styles(content, &mut found.counts);

    let counts = &mut found.counts;
    counts.style_reply = i32::from(posted.is_reply);
    counts.style_mention = i32::from(CALL.is_match(content));
    let text = content.trim_matches(is_space);
    match length(text) {
        0 => {}
        short if short < SHORT => counts.len_short = 1,
        long if long > LONG => counts.len_long = 1,
        _ => counts.len_medium = 1,
    }
    let is_blank = |character| is_space(character) || matches!(character, '\u{FE0F}' | '\u{200D}');
    counts.emoji_only = i32::from(
        counts.with_emoji == 1
            && posted.attachments.is_empty()
            && WRITTEN_EMOJI
                .replace_all(&without_emojis, "")
                .chars()
                .all(is_blank),
    );

    for sticker in &posted.stickers {
        match sticker.origin {
            StickerOrigin::Own => counts.sticker_guild += 1,
            StickerOrigin::External => counts.sticker_external += 1,
            StickerOrigin::Official => counts.sticker_standard += 1,
        }
    }
    found.stickers = posted.stickers;
    found
}

fn count_emojis(found: &mut Analysis) {
    let counts = &mut found.counts;
    for emoji in &found.emojis {
        if emoji.is_own {
            counts.emoji_guild += 1;
        } else {
            counts.emoji_external += 1;
        }
        counts.emoji_animated += i32::from(emoji.is_animated);
    }
    counts.emoji_unicode = i32::try_from(found.written_emojis.len()).unwrap_or(i32::MAX);
    let has_one = !found.emojis.is_empty() || !found.written_emojis.is_empty();
    counts.with_emoji = i32::from(has_one);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileKind {
    Image,
    Video,
    Audio,
    Other,
}

fn kind_of(attachment: &Attachment) -> FileKind {
    let kind = attachment.content_type.to_lowercase();
    let name = attachment.name.to_lowercase();
    let is = |start: &str, endings: &[&str]| {
        kind.starts_with(start) || endings.iter().any(|ending| name.ends_with(ending))
    };
    let images = [".png", ".jpg", ".jpeg", ".webp", ".avif", ".heic", ".bmp"];
    if is("image/", &images) {
        FileKind::Image
    } else if is("video/", &[".mp4", ".mov", ".webm", ".mkv", ".avi"]) {
        FileKind::Video
    } else if is(
        "audio/",
        &[".mp3", ".ogg", ".wav", ".flac", ".m4a", ".opus"],
    ) {
        FileKind::Audio
    } else {
        FileKind::Other
    }
}

fn is_gif(attachment: &Attachment) -> bool {
    attachment.content_type == "image/gif" || attachment.name.to_lowercase().ends_with(".gif")
}

/// A message is of one kind only: the most telling of what it holds.
fn count_kind(counts: &mut ContentDay, posted: &Posted<'_>, gif: Option<GifSource>) {
    let files: Vec<FileKind> = posted.attachments.iter().map(kind_of).collect();
    let has = |kind| files.contains(&kind);
    let kind = if posted.has_poll {
        &mut counts.type_poll
    } else if posted.is_voice {
        &mut counts.type_voice
    } else if !posted.stickers.is_empty() {
        &mut counts.type_sticker
    } else if gif.is_some() {
        &mut counts.type_gif
    } else if has(FileKind::Video) {
        &mut counts.type_video
    } else if has(FileKind::Image) {
        &mut counts.type_image
    } else if has(FileKind::Audio) {
        &mut counts.type_audio
    } else if has(FileKind::Other) {
        &mut counts.type_file
    } else if counts.with_link == 1 {
        &mut counts.type_link
    } else {
        &mut counts.type_text
    };
    *kind = 1;
    match gif {
        Some(GifSource::Tenor) => counts.gif_tenor = 1,
        Some(GifSource::Giphy) => counts.gif_giphy = 1,
        Some(GifSource::Upload) => counts.gif_upload = 1,
        Some(GifSource::Other) => counts.gif_other = 1,
        None => {}
    }
    let is_shown = gif.is_some() || files.iter().any(|kind| *kind != FileKind::Other);
    counts.with_media = i32::from(is_shown || posted.is_voice);
}
