//! Where what was found in a message goes: its counts, the emojis, stickers and sites it
//! used, and where those come from.
use super::{
    analysis::{Analysis, StickerOrigin},
    patterns::SERVER_EMOJI,
};
use crate::{
    asset_sources::{Kind, Sighting},
    waiting::{ItemKind, Moment, Place, Waiting},
};

/// Whether the message has an emoji of a server.
pub fn has_emoji(content: &str) -> bool {
    SERVER_EMOJI.is_match(content)
}

pub fn record(waiting: &mut Waiting, analysis: Analysis, place: Place, moment: Moment) {
    *waiting.content_day(place, moment) += analysis.counts;
    for emoji in &analysis.emojis {
        let kind = if emoji.is_own {
            ItemKind::EmojiGuild
        } else {
            ItemKind::EmojiExternal
        };
        waiting.add_item(place, kind, &emoji.id, moment);
    }
    for emoji in &analysis.written_emojis {
        waiting.add_item(place, ItemKind::EmojiUnicode, emoji, moment);
    }
    for sticker in &analysis.stickers {
        let kind = match sticker.origin {
            StickerOrigin::Own => ItemKind::StickerGuild,
            StickerOrigin::External => ItemKind::StickerExternal,
            StickerOrigin::Official => ItemKind::StickerStandard,
        };
        waiting.add_item(place, kind, &sticker.id, moment);
    }
    for site in &analysis.sites {
        waiting.add_item(place, ItemKind::Domain, site, moment);
    }
}

/// The emojis and the stickers of the message, posted on the server `guild`.
pub fn sightings(analysis: &Analysis, guild: u64) -> Vec<Sighting> {
    let emojis = analysis.emojis.iter().map(|emoji| Sighting {
        kind: Kind::Emoji,
        id: emoji.id.clone(),
        name: emoji.name.clone(),
        is_animated: emoji.is_animated,
        owner: emoji.is_own.then_some(guild),
        is_official: false,
    });
    let stickers = analysis.stickers.iter().map(|sticker| Sighting {
        kind: Kind::Sticker,
        id: sticker.id.clone(),
        name: sticker.name.clone(),
        is_animated: false,
        owner: (sticker.origin == StickerOrigin::Own).then_some(guild),
        is_official: sticker.origin == StickerOrigin::Official,
    });
    emojis.chain(stickers).collect()
}
