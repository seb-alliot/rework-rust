//! What somebody posted where only spam bots write: their words and their pictures join the
//! known scams.
// Bot: scamFilterService.ts, `recordScamImages`, `storeScamImage`.
use runique::prelude::*;

use super::dataset::{self, WrittenIn, kept_text};
use crate::content::{
    text_reading::text_in,
    vision::{
        handling::pictures::{Picture, Source, open_all},
        known_pictures::learning::{self, Origin},
    },
};

/// Its text is always read: the channel is rare, and what is posted there suspect. One that
/// fails doesn't stop the others.
pub async fn record(db: &ADb, guild_id: &str, user_id: &str, text: &str, pictures: Vec<Source>) {
    for picture in open_all(pictures).await {
        let read = text_in(picture.content.clone()).await;
        let origin = (Origin::Trap, read.as_deref());
        keep_picture(db, guild_id, &picture, origin, user_id).await;
    }
    dataset::record(db, guild_id, text, WrittenIn::Trap).await;
}

/// Refuses the picture of a scam from now on, with what is written in it. One without a QR
/// code nor the words of a scam proves nothing: spam bots also post memes.
pub async fn keep_picture(
    db: &ADb,
    guild_id: &str,
    picture: &Picture,
    (origin, text): (Origin, Option<&str>),
    user_id: &str,
) {
    let has_words = match text {
        Some(text) => dataset::record(db, guild_id, text, WrittenIn::Picture).await,
        None => false,
    };
    if !picture.has_qr_code && !has_words {
        return;
    }
    let text = text.and_then(kept_text);
    let kept = learning::keep(db, guild_id, picture, (origin, text), user_id).await;
    if let Err(error) = kept {
        tracing::error!(%error, guild_id, "image d'arnaque non enregistrée");
    }
}
