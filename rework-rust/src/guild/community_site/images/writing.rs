//! The writes on the images of the site: one sent, brought to the format and the size the
//! site shows, and one removed. The site reads them under `SITE_ASSETS_DIR`, as
//! `<server>/<id>.<extension>`.
// Bot: siteUploads.ts, which the other sources of images still use there.
use std::{
    io,
    path::{Path as FilePath, PathBuf},
    sync::LazyLock,
};

use runique::{
    axum::{
        body::{Body, Bytes, to_bytes},
        extract::{FromRequest, Multipart},
        http,
    },
    prelude::{serde_json::json, *},
    sea_orm::TransactionTrait,
    sha2::Digest,
    tokio::fs,
    utils::aliases::ADb,
};

use super::{Listed, image_as_json};
use crate::{SiteMember, forbidden, refused, sent_fields::invalid_field};
use base_bot::relay::forward_to_bot;
use base_database::db::short_id;
use base_images::{Written, as_webp};
use base_security::crypto::hex;
use base_settings::{repository::root, text};
use base_web::response::Failure;
use entities_websites::site_asset::{ActiveModel, Column, Entity};

const LARGEST: usize = 8 * 1024 * 1024;
/// With what the form adds around the image.
const LARGEST_REQUEST: usize = LARGEST + 64 * 1024;
/// What the images of a site weigh together.
const MOST_KEPT: i64 = 500 * 1024 * 1024;
const LONGEST_SIDE: u32 = 2400;
const QUALITY: u8 = 86;
const LONGEST_NAME: usize = 120;

static FOLDER: LazyLock<PathBuf> = LazyLock::new(|| {
    text("SITE_ASSETS_DIR").map_or_else(
        || root().join("data/site-assets"),
        |folder| PathBuf::from(folder.trim()),
    )
});

/// What an image is, by its first bytes: neither its name nor what the browser says of it
/// is believed.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Kept as it is: written again, it would no longer move.
    Gif,
    /// Can't be read here: the bot takes it.
    Avif,
    Other,
}

impl Kind {
    fn of(image: &[u8]) -> Option<Self> {
        if image.len() < 12 {
            return None;
        }
        let (start, brand) = (&image[..4], &image[8..12]);
        match start {
            b"GIF8" => Some(Self::Gif),
            b"\x89PNG" | [0xff, 0xd8, 0xff, _] => Some(Self::Other),
            b"RIFF" if brand == b"WEBP" => Some(Self::Other),
            _ if &image[4..8] == b"ftyp" && matches!(brand, b"avif" | b"avis") => Some(Self::Avif),
            _ => None,
        }
    }
}

/// `POST /assets`: the image of the field `file`.
pub async fn send(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let Some(site) = &member.site else {
        return Err(refused(StatusCode::NOT_FOUND, "site_missing"));
    };
    // Runique lets a form through without the header, for a field this one doesn't have.
    let is_ours = request.headers().contains_key("x-csrf-token");
    if !is_ours || !(member.manage || member.wiki || member.blog) {
        return Err(forbidden());
    }
    let (parts, body) = request.into_parts();
    let Ok(body) = to_bytes(body, LARGEST_REQUEST).await else {
        return Err(refused(StatusCode::PAYLOAD_TOO_LARGE, "too_large"));
    };
    let again = |parts| http::Request::from_parts(parts, Body::from(body.clone()));
    let (name, image) = sent_file(again(parts.clone()))
        .await
        .ok_or_else(invalid_field)?;
    let unfit = |code| refused(StatusCode::BAD_REQUEST, code);
    if image.len() > LARGEST {
        return Err(unfit("too_large"));
    }
    let kind = Kind::of(&image).ok_or_else(|| unfit("unsupported"))?;
    let (image, extension) = match kind {
        Kind::Avif => return Ok(forward_to_bot(again(parts)).await),
        Kind::Gif => (as_it_is(&image), "gif"),
        Kind::Other => {
            let image = as_webp(image, LONGEST_SIDE, QUALITY).await;
            (image.ok_or_else(|| unfit("unreadable"))?, "webp")
        }
    };
    let new = New {
        site_id: &site.id,
        member: &member,
        name: kept_name(&name),
        image,
        extension,
    };
    let kept = new.keep(&engine.db).await?;
    let asset = json!({ "asset": image_as_json(&kept) });
    Ok((StatusCode::CREATED, Json(asset)).into_response())
}

/// The name and the content of the file sent as `file`.
async fn sent_file(request: http::Request<Body>) -> Option<(String, Bytes)> {
    let mut form = Multipart::from_request(request, &()).await.ok()?;
    while let Some(field) = form.next_field().await.ok()? {
        if field.name() == Some("file") {
            let name = field.file_name()?.to_string();
            return Some((name, field.bytes().await.ok()?));
        }
    }
    None
}

/// A GIF, with the size its header gives.
fn as_it_is(image: &[u8]) -> Written {
    let side = |at: usize| u32::from(u16::from_le_bytes([image[at], image[at + 1]]));
    Written {
        content: image.to_vec(),
        width: side(6),
        height: side(8),
    }
}

/// `name` without what a file's name may not hold.
fn kept_name(name: &str) -> String {
    let is_kept = |letter: &char| letter.is_ascii_alphanumeric() || "_.- ".contains(*letter);
    let name: String = name.chars().filter(is_kept).take(LONGEST_NAME).collect();
    if name.is_empty() {
        "image".to_string()
    } else {
        name
    }
}

/// An image about to join those of a site.
struct New<'a> {
    site_id: &'a str,
    member: &'a SiteMember,
    name: String,
    image: Written,
    extension: &'static str,
}

impl New<'_> {
    /// The image once kept; the one already there when the site has it.
    async fn keep(self, db: &ADb) -> Result<Listed, Failure> {
        let content = self.image.content;
        let sha256 = hex(&Sha256::digest(&content));
        let same = search!(Entity => SiteId eq self.site_id, Sha256 eq sha256.as_str())
            .into_select()
            .into_partial_model::<Listed>()
            .one(db)
            .await?;
        if let Some(same) = same {
            return Ok(same);
        }
        let used = search!(Entity => SiteId eq self.site_id)
            .into_select()
            .select_only()
            .column_as(Column::SizeBytes.sum(), "used")
            .into_tuple::<Option<i64>>()
            .one(db)
            .await?;
        if used.flatten().unwrap_or(0) + content.len() as i64 > MOST_KEPT {
            return Err(refused(StatusCode::CONFLICT, "quota"));
        }

        let id = short_id();
        let guild_id = &self.member.guild_id;
        let place = format!("{guild_id}/{id}.{}", self.extension);
        // The row is only seen once its file is there.
        let transaction = db.begin().await?;
        let row = ActiveModel {
            id: Set(id),
            site_id: Set(self.site_id.to_string()),
            guild_id: Set(guild_id.clone()),
            file_name: Set(self.name),
            storage_key: Set(place.clone()),
            mime_type: Set(format!("image/{}", self.extension)),
            size_bytes: Set(content.len() as i32),
            width: Set(Some(self.image.width as i32)),
            height: Set(Some(self.image.height as i32)),
            sha256: Set(sha256),
            uploaded_by_id: Set(self.member.user_id.clone()),
            ..<ActiveModel as Default>::default()
        };
        let row = row.insert(&transaction).await?;
        let file = FOLDER.join(&place);
        if let Err(error) = write(&file, &content).await {
            tracing::error!(%error, file = %file.display(), "image du site non écrite");
            forget(&file).await;
            return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "internal"));
        }
        if let Err(error) = transaction.commit().await {
            forget(&file).await;
            return Err(error.into());
        }
        Ok(Listed {
            id: row.id,
            width: row.width,
            height: row.height,
            size_bytes: row.size_bytes,
            mime_type: row.mime_type,
            file_name: row.file_name,
            storage_key: row.storage_key,
        })
    }
}

async fn write(file: &FilePath, content: &[u8]) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).await?;
    }
    fs::write(file, content).await
}

/// Removes a file no row names any more.
async fn forget(file: &FilePath) {
    match fs::remove_file(file).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            tracing::warn!(%error, file = %file.display(), "image du site non effacée");
        }
        _ => {}
    }
}

#[derive(Deserialize)]
pub struct ImageInPath {
    image_id: String,
}

/// `DELETE /assets/{image_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(ImageInPath { image_id }): Path<ImageInPath>,
) -> Result<Response, Failure> {
    let Some(site) = member.site.as_ref().filter(|_| member.manage) else {
        return Err(forbidden());
    };
    let db = &engine.db;
    let image = search!(Entity => Id eq image_id.as_str(), SiteId eq site.id.as_str())
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "asset_missing"))?;
    Entity::delete_by_id(image.id).exec(db).await?;
    if !image.storage_key.is_empty() {
        forget(&FOLDER.join(&image.storage_key)).await;
    }
    Ok(Json(json!({ "ok": true })).into_response())
}
