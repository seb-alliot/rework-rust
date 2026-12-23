//! `GET /assets`: the images uploaded for the site.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::SiteMember;
use crate::{
    common::response::Failure,
    entities::site_asset::{Column, Entity, Model},
};

const MOST_IMAGES: u64 = 500;
/// Where the site serves its images (`SITE_ASSET_PATH_PREFIX` of the bot).
const SERVED_UNDER: &str = "/s/_/a/";

/// `GET /assets`: the latest images first; none for a server without a site.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
) -> Result<Response, Failure> {
    let Some(site) = &member.site else {
        return Ok(Json(json!({ "assets": [] })).into_response());
    };
    let images = Entity::find()
        .filter(Column::SiteId.eq(site.id.as_str()))
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_IMAGES)
        .all(&engine.db)
        .await?;
    let assets: Vec<Value> = images.iter().map(shown).collect();
    Ok(Json(json!({ "assets": assets })).into_response())
}

fn shown(image: &Model) -> Value {
    let extension = extension_of(&image.storage_key);
    json!({
        "id": image.id,
        "url": format!("{SERVED_UNDER}{}.{extension}", image.id),
        "width": image.width,
        "height": image.height,
        "sizeBytes": image.size_bytes,
        "mimeType": image.mime_type,
        "fileName": image.file_name,
    })
}

/// What follows the last dot of the file's name, `webp` without any.
fn extension_of(storage_key: &str) -> &str {
    let name = storage_key.rsplit('/').next().unwrap_or(storage_key);
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => &name[dot + 1..],
        _ => "webp",
    }
}
