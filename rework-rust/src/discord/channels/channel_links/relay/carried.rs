//! What a bridge lets through of a message.
use runique::{prelude::*, tokio::sync::OnceCell, translation::Lang};

use super::original::{CarriedFile, Held, Original};
use base_discord::{
    requests::{
        attached_files::{AttachedFile, DistantFile, downloaded},
        messages::Embed,
    },
    server_content::expressions::Sticker,
};
use discord_shared::language::said;
use guild_channels::bridges::channel_links::kept_bridges::KeptBridge;

/// A sticker drawn by Discord's own means: it has no picture.
const LOTTIE: u8 = 3;
const GIF: u8 = 4;

static UNSAFE_LETTERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^\w.-]+").expect("the pattern is valid"));

pub struct Carried<'a> {
    text: &'a str,
    forwarded: String,
    /// Names the stickers that have no picture.
    note: String,
    /// Those of the message, those forwarded, then the stickers.
    pub files: Vec<CarriedFile>,
    pub embeds: Vec<Embed>,
    /// In the order of `files`; none when one of them couldn't be read.
    contents: OnceCell<Vec<AttachedFile>>,
}

/// The picture of a sticker: Discord lets no webhook send one.
fn pictured(sticker: &Sticker) -> CarriedFile {
    let ending = if sticker.format_type == GIF {
        "gif"
    } else {
        "png"
    };
    let name = UNSAFE_LETTERS.replace_all(&sticker.name, "_");
    let name = if name.is_empty() { "sticker" } else { &name };
    CarriedFile {
        file: DistantFile {
            name: format!("{name}.{ending}"),
            url: sticker.address(),
            size: 0,
        },
        is_picture: true,
    }
}

impl<'a> Carried<'a> {
    pub fn new(original: &'a Original, bridge: &KeptBridge) -> Self {
        let own = &original.own;
        let forwarded = &original.forwarded;
        let mut files = Vec::new();
        let mut note = Vec::new();
        if bridge.relays_images {
            let all = || std::iter::once(own).chain(forwarded);
            files.extend(all().flat_map(|held| held.files.iter().cloned()));
            for sticker in all().flat_map(|held| &held.stickers) {
                if sticker.format_type == LOTTIE {
                    note.push(format!("*[sticker : {}]*", sticker.name));
                } else {
                    files.push(pictured(sticker));
                }
            }
        }
        let texts: Vec<&str> = forwarded
            .iter()
            .map(|held| held.text.as_str())
            .filter(|text| bridge.relays_text && !text.is_empty())
            .collect();
        let embeds = |held: &Held| held.embeds.clone();
        Self {
            text: if bridge.relays_text { &own.text } else { "" },
            forwarded: texts.join("\n\n"),
            note: note.join("\n"),
            files,
            embeds: if bridge.relays_embeds {
                forwarded.iter().flat_map(embeds).collect()
            } else {
                Vec::new()
            },
            contents: OnceCell::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
            && self.forwarded.is_empty()
            && self.note.is_empty()
            && self.files.is_empty()
            && self.embeds.is_empty()
    }

    /// Its text, after the message it answers.
    pub fn written(&self, lang: Lang, quote: &str) -> String {
        let mut written = quote.to_string();
        if !self.forwarded.is_empty() {
            let header = said(lang, "y6_clink_forward_header");
            written.push_str(&format!("{header}\n{}\n", self.forwarded));
        }
        written.push_str(self.text);
        if !self.note.is_empty() {
            if !written.is_empty() {
                written.push('\n');
            }
            written.push_str(&self.note);
        }
        written
    }

    /// The files, but for the one at `shown` which shows by its address. Read once for all
    /// the channels.
    pub async fn contents(&self, shown: Option<usize>) -> Vec<AttachedFile> {
        if self.files.is_empty() || (self.files.len() == 1 && shown.is_some()) {
            return Vec::new();
        }
        let read = self.contents.get_or_init(|| async {
            let files: Vec<DistantFile> = self
                .files
                .iter()
                .map(|carried| carried.file.clone())
                .collect();
            downloaded(&files).await.unwrap_or_else(|error| {
                tracing::warn!(%error, "fichiers d'un message non relayés");
                Vec::new()
            })
        });
        let read = read.await.iter().enumerate();
        read.filter(|(place, _)| Some(*place) != shown)
            .map(|(_, file)| file.clone())
            .collect()
    }
}
