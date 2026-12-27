//! `GET /assets`: the images uploaded for the site.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::DerivePartialModel;

use super::SiteMember;
use base_web::response::Failure;
use entities_websites::site_asset::{Column, Entity};

const MOST_IMAGES: u64 = 500;
/// Where the site serves its images (`SITE_ASSET_PATH_PREFIX` of the bot).
const SERVED_UNDER: &str = "/s/_/a/";

#[derive(Serialize)]
pub struct AssetsAnswer<'a> {
    pub assets: Vec<ShownImage<'a>>,
}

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
        .into_partial_model::<Listed>()
        .all(&engine.db)
        .await?;
    let assets: Vec<_> = images.iter().map(image_as_json).collect();
    Ok(Json(AssetsAnswer { assets }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownImage<'a> {
    pub id: &'a str,
    pub url: String,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub size_bytes: i32,
    pub mime_type: &'a str,
    pub file_name: &'a str,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Listed {
    id: String,
    width: Option<i32>,
    height: Option<i32>,
    size_bytes: i32,
    mime_type: String,
    file_name: String,
    storage_key: String,
}

fn image_as_json(image: &Listed) -> ShownImage<'_> {
    let extension = extension_of(&image.storage_key);
    ShownImage {
        id: &image.id,
        url: format!("{SERVED_UNDER}{}.{extension}", image.id),
        width: image.width,
        height: image.height,
        size_bytes: image.size_bytes,
        mime_type: &image.mime_type,
        file_name: &image.file_name,
    }
}

/// What follows the last dot of the file's name, `webp` without any.
fn extension_of(storage_key: &str) -> &str {
    let name = storage_key.rsplit('/').next().unwrap_or(storage_key);
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => &name[dot + 1..],
        _ => "webp",
    }
}
