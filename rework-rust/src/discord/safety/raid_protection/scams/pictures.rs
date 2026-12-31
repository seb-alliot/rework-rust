//! The scams of the pictures while Vision is off, which looks at them otherwise: the QR
//! codes of the newcomers, and what is written in their pictures.
// Bot: scamFilterService.ts, `handleScamMessage`.
use runique::{prelude::tracing, translation::Lang};

use crate::pictures::{newcomers, sources};
use discord_automod::message_filters::posted::Posted;
use entities_protection::raid_protection_config::Model as Settings;
use guild_moderation::bot_texts::said;
use guild_raid_protection::content::{
    scams::{found_in_picture, trapped::keep_picture},
    text_in,
    vision::{handling::pictures::open_all, known_pictures::learning::Origin},
};

/// Why a picture of the message is a scam. It joins the known ones.
pub(super) async fn find(posted: &Posted<'_>, settings: &Settings, lang: Lang) -> Option<String> {
    let (looks_for_codes, reads) = (settings.scam_qr_filter_enabled, settings.scam_ocr_enabled);
    if settings.vision_enabled || (!looks_for_codes && !reads) {
        return None;
    }
    let attached = sources::attached_to(posted.message);
    if attached.is_empty() || !newcomers::is_author_one(posted, settings).await {
        return None;
    }
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    let user_id = posted.author.id();
    let pictures = open_all(attached).await;
    let with_code = pictures.iter().find(|picture| picture.has_qr_code);
    if looks_for_codes && let Some(picture) = with_code {
        let text = if reads {
            text_in(picture.content.clone()).await
        } else {
            None
        };
        let origin = (Origin::QrCode, text.as_deref());
        keep_picture(db, guild_id, picture, origin, user_id).await;
        return Some(said(lang, "x8_scam_reason_qr", &[]));
    }
    if !reads {
        return None;
    }
    for picture in &pictures {
        let Some(text) = text_in(picture.content.clone()).await else {
            continue;
        };
        match found_in_picture(db, guild_id, &text, settings).await {
            Ok(Some(found)) => {
                let origin = (Origin::Text, Some(text.as_str()));
                keep_picture(db, guild_id, picture, origin, user_id).await;
                let reason = found.reason(lang);
                return Some(said(lang, "x8_scam_reason_image", &[("reason", &reason)]));
            }
            Ok(None) => {}
            Err(error) => {
                tracing::error!(%error, guild_id, "arnaques connues hors d'atteinte");
            }
        }
    }
    None
}
