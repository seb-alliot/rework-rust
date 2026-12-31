//! The pictures of a newcomer the catalogue doesn't know: a QR code is for the staff to
//! judge, the words of a scam are enough by themselves.
// Bot: visionService.ts, `inspectUnmatchedImages`, `handleDeepImageInspection`.
use runique::{
    prelude::{Arc, tracing},
    translation::Lang,
};

use super::{
    doubtful::{self, Doubt},
    newcomers,
    punishment::{Refused, punish},
};
use discord_automod::message_filters::posted::Posted;
use entities_protection::raid_protection_config::Model as Settings;
use guild_moderation::bot_texts::said;
use guild_raid_protection::content::{
    scams::{
        self,
        dataset::{self, WrittenIn},
    },
    text_in,
    vision::{
        handling::pictures::Picture,
        known_pictures::learning::{self, Origin},
    },
};

pub(super) async fn refuse(
    posted: &Posted<'_>,
    settings: &Settings,
    pictures: &[Arc<Picture>],
) -> bool {
    let (looks_for_codes, reads) = (settings.scam_qr_filter_enabled, settings.scam_ocr_enabled);
    let has_nothing = pictures.is_empty() || (!looks_for_codes && !reads);
    if has_nothing || !newcomers::is_author_one(posted, settings).await {
        return false;
    }
    let lang = posted.lang().await;
    // It can be a ticket, a Wi-Fi or a stolen account: the staff judges.
    let with_code = pictures.iter().find(|picture| picture.has_qr_code);
    if looks_for_codes && let Some(picture) = with_code {
        let doubt = Doubt {
            picture,
            list: None,
            close_to: None,
            score: 0.0,
            summary: said(lang, "x9_vision_qr_summary", &[]),
            title: said(lang, "x9_vision_qr_title", &[]),
        };
        return doubtful::ask(posted, settings, doubt, lang).await;
    }
    if !reads {
        return false;
    }
    scams::keep_fresh();
    for picture in pictures {
        let Some(text) = text_in(picture.content.clone()).await else {
            continue;
        };
        if let Some(why) = scam_in(posted, settings, &text, lang).await {
            refuse_text(posted, settings, (picture, &text), &why, lang).await;
            return true;
        }
    }
    false
}

/// Why the text is one of a scam.
async fn scam_in(
    posted: &Posted<'_>,
    settings: &Settings,
    text: &str,
    lang: Lang,
) -> Option<String> {
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    let found = scams::found_in_picture(db, guild_id, text, settings).await;
    let found = found.unwrap_or_else(|error| {
        tracing::error!(%error, guild_id, "arnaques connues hors d'atteinte");
        None
    });
    found.map(|found| found.reason(lang))
}

/// The next copy of the picture is then told without reading it.
async fn refuse_text(
    posted: &Posted<'_>,
    settings: &Settings,
    (picture, text): (&Picture, &str),
    why: &str,
    lang: Lang,
) {
    let (db, guild_id, user_id) = (&posted.engine.db, posted.guild_id, posted.author.id());
    tracing::warn!(guild_id, user_id, "image au texte d'arnaque supprimée");
    dataset::record(db, guild_id, text, WrittenIn::Picture).await;
    if !picture.fingerprint.is_flat {
        let origin = (Origin::Text, dataset::kept_text(text));
        if let Err(error) = learning::keep(db, guild_id, picture, origin, user_id).await {
            tracing::warn!(%error, guild_id, "image au texte d'arnaque non apprise");
        }
    }
    posted.remove().await;

    let named = |name: &str| said(lang, &format!("x9_vision_{name}"), &[]);
    let refused = Refused {
        picture,
        list: None,
        kind: "OCR",
        match_id: None,
        similarity: None,
        reason: said(lang, "x9_vision_reason_ocr", &[("detail", why)]),
        title: named("deep_title"),
        details: [
            (named("field_detection"), named("deep_detection")),
            (named("field_learning"), named("deep_learning")),
        ],
    };
    punish(posted, settings, refused, lang).await;
}
