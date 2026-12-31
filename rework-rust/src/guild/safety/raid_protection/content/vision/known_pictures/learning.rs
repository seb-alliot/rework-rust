//! What the catalogue learns from the pictures refused: the next copy is told at once.
// Bot: visionService.ts, `learnVariant`, `recordHit`, `autoIndexDetectedImage`;
// scamFilterService.ts, `storeScamImage`.
use runique::prelude::*;
use sea_query::OnConflict;

use crate::content::vision::{
    BLOCKED,
    handling::{
        matching::{How, Match},
        pictures::Picture,
    },
    known_pictures::{catalogue, promotion},
};
use base_database::{data_server::data_server, db::now};
use base_writing::sent_values::cut_text;
use entities_protection::scam_image_hash as image;

/// More variants of a picture teach nothing.
const MOST_VARIANTS: u64 = 25;
const LONGEST_NAME: usize = 200;

/// Why a picture joins the catalogue.
#[derive(Clone, Copy)]
pub enum Origin {
    /// Posted in the channel that traps spam bots.
    Trap,
    QrCode,
    /// The words written in it.
    Text,
}

impl Origin {
    fn as_str(self) -> &'static str {
        match self {
            Self::Trap => "HONEYPOT",
            Self::QrCode => "QR",
            Self::Text => "OCR",
        }
    }
}

/// Counts the match, and keeps the picture as a variant when it is another file. Never gets
/// in the way of the sanction.
pub async fn learn_from(db: &ADb, guild_id: &str, found: &Match) {
    let learnt = async {
        count_hit(db, &found.entry.id).await?;
        if found.how != How::SameFile {
            keep_variant(db, guild_id, found).await?;
        }
        Ok::<_, DbErr>(())
    };
    if let Err(error) = learnt.await {
        tracing::warn!(%error, guild_id, "image refusée non apprise");
    }
    catalogue::forget(db, guild_id).await;
}

async fn count_hit(db: &ADb, entry_id: &str) -> Result<(), DbErr> {
    use runique::sea_orm::ExprTrait;

    let one_more = Expr::col(image::Column::Hits).add(1);
    image::Entity::update_many()
        .col_expr(image::Column::Hits, one_more)
        .col_expr(image::Column::LastSeenAt, Expr::value(now()))
        .filter(image::Column::Id.eq(entry_id))
        .exec(db)
        .await?;
    Ok(())
}

/// Tied to the first picture: a variant of a variant would let the catalogue drift.
async fn keep_variant(db: &ADb, guild_id: &str, found: &Match) -> Result<(), DbErr> {
    let entry = &found.entry;
    let first = entry.parent_id.as_ref().unwrap_or(&entry.id);
    let variants = search!(image::Entity => ParentId eq first.as_str())
        .count(db)
        .await?;
    if variants >= MOST_VARIANTS {
        return Ok(());
    }
    let data_id = data_server(db, guild_id).await;
    let is_from_here = entry.guild_id.as_deref() == Some(data_id.as_str());
    let picture = &found.picture;
    let thumb = picture.thumbnail().await;
    let variant = image::ActiveModel {
        list_id: Set(entry.list_id.clone().filter(|_| is_from_here)),
        parent_id: Set(Some(first.clone())),
        source: Set("VARIANT".to_string()),
        ..row_of(&data_id, picture, thumb.clone())
    };
    // Two copies posted at once: the first is enough.
    image::Entity::insert(variant)
        .on_conflict(OnConflict::new().do_nothing().to_owned())
        .exec_without_returning(db)
        .await?;
    if entry.list_id.is_none() {
        promotion::share_picture(db, picture, thumb).await?;
    }
    Ok(())
}

/// Refuses `picture` from now on, for what gave it away; `text` is what was read in it, and
/// `added_by` who posted it.
pub async fn keep(
    db: &ADb,
    guild_id: &str,
    picture: &Picture,
    (origin, text): (Origin, Option<String>),
    added_by: &str,
) -> Result<(), DbErr> {
    let data_id = data_server(db, guild_id).await;
    let thumb = picture.thumbnail().await;
    // What was known of the picture is completed, never taken away.
    let mut completed = vec![image::Column::Phash, image::Column::Fingerprint];
    if thumb.is_some() {
        completed.push(image::Column::Thumb);
    }
    if text.is_some() {
        completed.push(image::Column::OcrText);
    }
    let kept = image::ActiveModel {
        source: Set(origin.as_str().to_string()),
        added_by: Set(Some(added_by.to_string())),
        ocr_text: Set(text),
        ..row_of(&data_id, picture, thumb.clone())
    };
    let is_known = OnConflict::columns([image::Column::GuildId, image::Column::Hash])
        .update_columns(completed)
        .to_owned();
    image::Entity::insert(kept)
        .on_conflict(is_known)
        .exec_without_returning(db)
        .await?;
    promotion::share_picture(db, picture, thumb).await?;
    catalogue::forget(db, guild_id).await;
    Ok(())
}

/// What is written of a picture, whatever brought it. `data_id` is the server whose data is
/// used.
fn row_of(data_id: &str, picture: &Picture, thumb: Option<String>) -> image::ActiveModel {
    image::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(Some(data_id.to_string())),
        hash: Set(picture.sha256.clone()),
        phash: Set(Some(picture.fingerprint.first_hash())),
        fingerprint: Set(Some(picture.fingerprint.written())),
        thumb: Set(thumb),
        filename: Set(Some(cut_text(&picture.name, LONGEST_NAME).to_string())),
        status: Set(BLOCKED.to_string()),
        created_at: Set(now()),
        ..Default::default()
    }
}
