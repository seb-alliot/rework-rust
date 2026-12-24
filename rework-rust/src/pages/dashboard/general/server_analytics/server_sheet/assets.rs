//! The emojis, the stickers and the images of the server.
use runique::prelude::*;

use super::opened_server::Opened;
use crate::{drawing::chart_card::written_number, server_sheet::answer::Asset};
use pages_core::dashboard::shared::{
    people::initial_avatars::DISCORD_IMAGES, writing::translated_texts::text_with,
};

#[derive(Serialize)]
pub(super) struct AssetsTab {
    emojis_title: String,
    pub(super) emojis: Vec<ShownAsset>,
    stickers_title: String,
    pub(super) stickers: Vec<ShownAsset>,
}

#[derive(Serialize)]
pub(super) struct ShownAsset {
    pub(super) name: String,
    pub(super) image_url: String,
    pub(super) uses: String,
}

impl Opened<'_> {
    pub(super) fn assets(&self) -> AssetsTab {
        let assets = &self.answer.assets;
        let counted =
            |name: &str, all: &[Asset]| text_with(name, &[("count", &all.len().to_string())]);
        let shown = |all: &[Asset], name: fn(&Asset) -> String| {
            all.iter()
                .map(|asset| ShownAsset {
                    name: name(asset),
                    image_url: discord_image(Some(&asset.image_url)).unwrap_or_default(),
                    uses: text_with("svd_assets_uses", &[("count", &written_number(asset.uses))]),
                })
                .collect()
        };
        AssetsTab {
            emojis_title: counted("svd_assets_emojis", &assets.emojis),
            emojis: shown(&assets.emojis, emoji_name),
            stickers_title: counted("svd_assets_stickers", &assets.stickers),
            stickers: shown(&assets.stickers, sticker_name),
        }
    }
}

pub(super) fn emoji_name(emoji: &Asset) -> String {
    format!(":{}:", emoji.name.as_deref().unwrap_or("emoji"))
}

pub(super) fn sticker_name(sticker: &Asset) -> String {
    let name = sticker.name.clone();
    name.unwrap_or_else(|| "Sticker".to_string())
}

/// The page's policy refuses the images of anyone else.
pub(super) fn discord_image(url: Option<&str>) -> Option<String> {
    url.filter(|url| url.starts_with(DISCORD_IMAGES))
        .map(str::to_string)
}
