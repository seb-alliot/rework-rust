//! A picture enough servers refuse is then refused by all of them.
// Bot: scamDatasetService.ts, `promoteImageIfWidespread`, `guildsKnowingImage`.
use runique::{prelude::*, sea_orm::ExprTrait};
use sea_query::{BinOper, Func, FunctionCall, OnConflict, extension::postgres::PgBinOper};

use crate::content::{
    ENOUGH_SERVERS,
    vision::{
        BLOCKED,
        handling::pictures::Picture,
        recognition::{comparison::compare, fingerprint::Fingerprint},
    },
};
use base_database::db::now;
use entities_protection::scam_image_hash as image;

/// Bits of the first hash that differ, for a picture worth comparing in full.
const MOST_BITS: i64 = 10;
const MOST_COMPARED: u64 = 500;

/// What is known of the picture to share.
pub(in crate::content::vision) struct Shared {
    pub sha256: String,
    pub first_hash: Option<String>,
    pub filename: Option<String>,
    pub fingerprint: String,
    pub thumb: Option<String>,
}

pub(in crate::content::vision) async fn share_picture(
    db: &ADb,
    picture: &Picture,
    thumb: Option<String>,
) -> Result<(), DbErr> {
    let shared = Shared {
        sha256: picture.sha256.clone(),
        first_hash: Some(picture.fingerprint.first_hash()),
        filename: Some(picture.name.clone()),
        fingerprint: picture.fingerprint.written(),
        thumb,
    };
    share(db, shared).await
}

pub(in crate::content::vision) async fn share(db: &ADb, shared: Shared) -> Result<(), DbErr> {
    let servers = servers_that_know(db, &shared).await?;
    if servers < ENOUGH_SERVERS {
        return Ok(());
    }
    let known = search!(image::Entity => Hash eq shared.sha256.as_str(), GuildId isnull)
        .count(db)
        .await?;
    if known > 0 {
        return Ok(());
    }
    let row = image::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(None),
        hash: Set(shared.sha256),
        phash: Set(shared.first_hash),
        fingerprint: Set(Some(shared.fingerprint)),
        thumb: Set(shared.thumb),
        filename: Set(shared.filename),
        source: Set("HONEYPOT".to_string()),
        status: Set(BLOCKED.to_string()),
        created_at: Set(now()),
        ..Default::default()
    };
    image::Entity::insert(row)
        .on_conflict(OnConflict::new().do_nothing().to_owned())
        .exec_without_returning(db)
        .await?;
    tracing::info!(servers, "image refusée sur tous les serveurs");
    Ok(())
}

/// How many servers refuse this very file, or one that shows the same picture: a scam is
/// never posted twice as the same file.
async fn servers_that_know(db: &ADb, shared: &Shared) -> Result<u64, DbErr> {
    let same = image::Entity::find()
        .select_only()
        .column(image::Column::GuildId)
        .filter(image::Column::Hash.eq(shared.sha256.as_str()))
        .filter(image::Column::GuildId.is_not_null())
        .into_tuple::<String>()
        .all(db)
        .await?;
    let mut servers: HashSet<String> = same.into_iter().collect();
    let print = Fingerprint::read(&shared.fingerprint);
    if let (Some(print), Some(first_hash)) = (print, &shared.first_hash) {
        match close_to(db, first_hash).await {
            Ok(close) => {
                let copies = close.into_iter().filter(|(_, known)| {
                    let known = Fingerprint::read(known);
                    let likeness = known.and_then(|known| compare(&print, &known));
                    likeness.is_some_and(|likeness| likeness.is_certain)
                });
                servers.extend(copies.map(|(guild_id, _)| guild_id));
            }
            // PostgreSQL counts bits since its version 14: before, only the same file counts.
            Err(error) => tracing::debug!(%error, "images voisines introuvables"),
        }
    }
    Ok(servers.len() as u64)
}

/// The server and the fingerprint of the pictures whose first hash is close to this one. The
/// lists of a server are its own business: they don't count.
async fn close_to(db: &ADb, first_hash: &str) -> Result<Vec<(String, String)>, DbErr> {
    let bits = |text: Expr| -> FunctionCall { Func::cast_as(text, "bit(64)") };
    let written = Expr::val("x").binary(
        PgBinOper::Concatenate,
        Expr::col((image::Entity, image::Column::Phash)),
    );
    let looked_for = Expr::val(format!("x{first_hash}"));
    let differing = bits(written).binary(BinOper::Custom("#"), bits(looked_for));
    let is_hash = Expr::col((image::Entity, image::Column::Phash))
        .binary(PgBinOper::Regex, Expr::val("^[0-9a-f]{16}$"));
    image::Entity::find()
        .select_only()
        .columns([image::Column::GuildId, image::Column::Fingerprint])
        .filter(image::Column::GuildId.is_not_null())
        .filter(image::Column::Status.eq(BLOCKED))
        .filter(image::Column::ListId.is_null())
        .filter(image::Column::Fingerprint.is_not_null())
        .filter(is_hash)
        .filter(Func::cust("bit_count").arg(differing).lte(MOST_BITS))
        .limit(MOST_COMPARED)
        .into_tuple()
        .all(db)
        .await
}
