//! What an announcement is written with: the pictures Kotbo hosts, the
//! templates and the emojis of the bot.
use runique::prelude::*;

use super::answers::{BotEmoji, Hosted, Media, SavedTemplate};
use pages_core::dashboard::shared::writing::translated_texts::{decimal, number, text, text_with};

const KILOBYTE: i64 = 1024;
const MEGABYTE: i64 = KILOBYTE * 1024;
const EMOJI_IMAGES: &str = "https://cdn.discordapp.com/emojis/";

/// `820 o`, `12 Ko`, then `3,4 Mo`.
fn weight(bytes: i64) -> String {
    let (name, written) = if bytes < KILOBYTE {
        ("cns_bytes", number(bytes))
    } else if bytes < MEGABYTE {
        let kilobytes = (bytes as f64 / KILOBYTE as f64).round();
        ("cns_kilobytes", number(kilobytes as i64))
    } else {
        let megabytes = bytes as f64 / MEGABYTE as f64;
        ("cns_megabytes", decimal(megabytes, 1))
    };
    text_with(name, &[("n", &written)])
}

#[derive(Serialize)]
pub struct Library {
    /// Why the pictures couldn't be read.
    failure: Option<String>,
    /// `12 Ko / 512 Mo`
    used: String,
    /// `Médiathèque (3)`
    button: String,
    pictures: Vec<Picture>,
}

#[derive(Serialize)]
struct Picture {
    id: String,
    name: String,
    url: String,
    weight: String,
    uses: String,
    /// Asked before it is deleted.
    question: String,
}

impl Library {
    pub fn of(read: Result<Media, String>) -> Self {
        let (read, failure) = match read {
            Ok(read) => (read, None),
            Err(why) => (Media::default(), Some(why)),
        };
        let count = number(read.media.len() as i64);
        Self {
            failure,
            used: format!("{} / {}", weight(read.used_bytes), weight(read.quota_bytes)),
            button: text_with("cns_bc_library_n", &[("n", &count)]),
            pictures: read.media.into_iter().map(Picture::of).collect(),
        }
    }

    pub fn count(&self) -> usize {
        self.pictures.len()
    }
}

impl Picture {
    fn of(hosted: Hosted) -> Self {
        let uses = number(hosted.usage_count);
        let mut question = text_with("cns_bc_media_ask", &[("name", &hosted.file_name)]);
        if hosted.usage_count > 0 {
            question.push('\n');
            question.push_str(&text_with("cns_bc_media_ask_used", &[("n", &uses)]));
        }
        Self {
            id: hosted.id,
            url: hosted.url,
            weight: weight(hosted.size),
            uses: text_with("cns_bc_media_uses", &[("n", &uses)]),
            question,
            name: hosted.file_name,
        }
    }
}

#[derive(Serialize)]
pub struct Templates {
    /// Why they couldn't be read.
    failure: Option<String>,
    /// `Modèles (3)`
    button: String,
    rows: Vec<Template>,
}

#[derive(Serialize)]
struct Template {
    id: String,
    name: String,
    title: String,
    message: String,
    color: String,
}

impl Templates {
    pub fn of(read: &Result<Vec<SavedTemplate>, String>) -> Self {
        let saved = read.as_deref().unwrap_or_default();
        let count = number(saved.len() as i64);
        Self {
            failure: read.as_ref().err().cloned(),
            button: text_with("cns_bc_templates_n", &[("n", &count)]),
            rows: saved
                .iter()
                .map(|template| {
                    let title = template.draft.title.clone();
                    Template {
                        id: template.id.clone(),
                        name: template.name.clone(),
                        title: title
                            .filter(|title| !title.is_empty())
                            .unwrap_or_else(|| text("cns_bc_untitled")),
                        message: template.draft.message.clone(),
                        color: template.draft.color.clone(),
                    }
                })
                .collect(),
        }
    }

    pub fn count(&self) -> usize {
        self.rows.len()
    }
}

/// An emoji of the picker, which the script reads to draw the preview.
#[derive(Serialize)]
pub struct Emoji {
    key: String,
    /// Its name on Discord, empty when it isn't there.
    name: String,
    /// Written in the text when it is picked.
    inserted: String,
    formatted: String,
    glyph: String,
    image: Option<String>,
}

impl Emoji {
    pub fn of(emoji: BotEmoji) -> Self {
        let on_discord = emoji
            .formatted
            .strip_prefix('<')
            .and_then(|rest| rest.strip_suffix('>'))
            .and_then(|inside| inside.strip_prefix('a').unwrap_or(inside).strip_prefix(':'))
            .and_then(|inside| inside.split_once(':'))
            .map(|(name, id)| (name.to_string(), format!("{EMOJI_IMAGES}{id}.webp?size=48")));
        let (name, image) = on_discord.unzip();
        let name = name.unwrap_or_default();
        let inserted = [&name, &emoji.discord_name, &emoji.key]
            .into_iter()
            .find(|name| !name.is_empty())
            .cloned();
        Self {
            inserted: inserted.unwrap_or_default(),
            name,
            image,
            key: emoji.key,
            formatted: emoji.formatted,
            glyph: emoji.unicode.unwrap_or_default(),
        }
    }
}
