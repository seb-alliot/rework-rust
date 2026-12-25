//! `/api/admin/broadcast/media`: the pictures of the announcements. Discord
//! only shows one behind a public address that lasts: Kotbo keeps them, and
//! serves them by their token (`broadcast_media`).
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use crate::{Admin, Decision};
use base::common::{
    security::{crypto::random_text, node_base64::bytes_in},
    web::{
        public_address::api_url,
        request::JsonBody,
        response::Failure,
        sent_values::{cut_text, text},
    },
    writing::format::iso_date,
};
use entities_kotbo_admin::broadcast_media::{ActiveModel, Column, Entity};

const TARGET: &str = "broadcast_media";

/// The pictures Discord shows, with their extension.
const KINDS: [(&str, &str); 4] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
];
const LARGEST_PICTURE: usize = 8 * 1024 * 1024;
/// What all the pictures may weigh.
const LARGEST_TOTAL: i64 = 512 * 1024 * 1024;
const LONGEST_NAME: usize = 120;
const USUAL_LISTED: f64 = 60.0;
const MOST_LISTED: f64 = 200.0;

fn extension_of(kind: &str) -> Option<&'static str> {
    KINDS
        .iter()
        .find(|(known, _)| *known == kind)
        .map(|(_, extension)| *extension)
}

/// Whether the bytes are those of a picture of the type `kind`.
fn starts_as(bytes: &[u8], kind: &str) -> bool {
    match kind {
        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1A\n"),
        "image/jpeg" => bytes.starts_with(b"\xFF\xD8\xFF"),
        "image/gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        _ => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
    }
}

/// A picture without its bytes.
struct Picture {
    id: String,
    token: String,
    file_name: String,
    kind: String,
    size: i32,
    uploaded_by: String,
    usage_count: i32,
    created_at: NaiveDateTime,
}

impl Picture {
    fn shown(&self, api: &str) -> Value {
        // Discord guesses from the address that it is a picture.
        let extension = extension_of(&self.kind).unwrap_or("png");
        json!({
            "id": self.id,
            "fileName": self.file_name,
            "mimeType": self.kind,
            "size": self.size,
            "url": format!("{api}/api/public/broadcast-media/{}.{extension}", self.token),
            "uploadedBy": self.uploaded_by,
            "usageCount": self.usage_count,
            "createdAt": iso_date(&self.created_at),
        })
    }
}

/// What the pictures weigh, in bytes.
async fn weight(db: &ADb) -> Result<i64, DbErr> {
    let total: Option<Option<i64>> = Entity::find()
        .select_only()
        .column_as(Column::Size.sum(), "total")
        .into_tuple()
        .one(db)
        .await?;
    Ok(total.flatten().unwrap_or(0))
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    limit: String,
}

/// `GET /api/admin/broadcast/media`: the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let listed = asked.limit.trim().parse::<f64>().ok();
    let listed = listed.filter(|listed| !listed.is_nan() && *listed != 0.0);
    let listed = listed.unwrap_or(USUAL_LISTED).clamp(1.0, MOST_LISTED) as u64;
    type Row = (
        String,
        String,
        String,
        String,
        i32,
        String,
        i32,
        NaiveDateTime,
    );
    // Their bytes stay in the database.
    let pictures = Entity::find()
        .select_only()
        .columns([
            Column::Id,
            Column::Token,
            Column::FileName,
            Column::MimeType,
            Column::Size,
            Column::UploadedBy,
            Column::UsageCount,
            Column::CreatedAt,
        ])
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(listed)
        .into_tuple::<Row>()
        .all(db);
    let (pictures, used) = tokio::try_join!(pictures, weight(db))?;

    let api = api_url();
    let pictures: Vec<Value> = pictures
        .into_iter()
        .map(
            |(id, token, file_name, kind, size, uploaded_by, usage_count, created_at)| {
                let picture = Picture {
                    id,
                    token,
                    file_name,
                    kind,
                    size,
                    uploaded_by,
                    usage_count,
                    created_at,
                };
                picture.shown(&api)
            },
        )
        .collect();
    Ok(Json(json!({
        "media": pictures,
        "usedBytes": used,
        "quotaBytes": LARGEST_TOTAL,
    }))
    .into_response())
}

/// The name of the file without what an address or a header would misread.
fn clean_name(sent: &str, extension: &str) -> String {
    let kept: String = sent
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | ' '))
        .collect();
    match cut_text(&kept, LONGEST_NAME) {
        "" => format!("image.{extension}"),
        name => name.to_string(),
    }
}

/// `POST /api/admin/broadcast/media`: `{ mimeType, data, fileName? }`, the
/// picture in base64, alone or in a `data:` address.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, why);
    let sent = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or_default();
    let (kind, data) = (sent("mimeType"), sent("data"));
    if kind.is_empty() || data.is_empty() {
        return Err(refused(&t("api.evidence_file_missing_fields")));
    }
    let kind = kind.trim().to_lowercase();
    let Some(extension) = extension_of(&kind) else {
        let named = if kind.is_empty() { "inconnu" } else { &kind };
        return Err(refused(&tf("api.broadcast_media_type_refused", &[named])));
    };
    let encoded = match data.split_once(',') {
        Some((_, encoded)) if data.trim().starts_with("data:") => encoded,
        _ => data,
    };
    let bytes = bytes_in(encoded);
    if bytes.is_empty() {
        return Err(refused(&t("api.broadcast_media_empty")));
    }
    if bytes.len() > LARGEST_PICTURE {
        return Err(refused(&t("api.broadcast_media_too_large")));
    }
    if !starts_as(&bytes, &kind) {
        return Err(refused(&tf("api.broadcast_media_type_wrong", &[&kind])));
    }
    // At most `LARGEST_PICTURE`.
    let size = bytes.len() as i32;
    if weight(db).await? + i64::from(size) > LARGEST_TOTAL {
        return Err(refused(&t("api.broadcast_media_quota_exceeded")));
    }
    let token = random_text::<24>().ok_or_else(|| {
        let why = t("api.internal");
        Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
    })?;

    let picture = Picture {
        id: Uuid::now_v7().to_string(),
        token,
        file_name: clean_name(text(body.get("fileName")), extension),
        kind,
        size,
        uploaded_by: admin.session.user_id.clone(),
        usage_count: 0,
        created_at: Utc::now().naive_utc(),
    };
    // The bytes just sent aren't read back.
    let row = ActiveModel {
        id: Set(picture.id.clone()),
        token: Set(picture.token.clone()),
        file_name: Set(picture.file_name.clone()),
        mime_type: Set(picture.kind.clone()),
        size: Set(size),
        data: Set(bytes),
        uploaded_by: Set(picture.uploaded_by.clone()),
        usage_count: Set(picture.usage_count),
        created_at: Set(picture.created_at),
    };
    Entity::insert(row).exec_without_returning(db).await?;

    let kilobytes = (f64::from(size) / 1024.0).round();
    let decision = Decision {
        action: "broadcast.media.upload",
        target_type: Some(TARGET),
        target_id: Some(&picture.id),
        summary: format!(
            "Image de broadcast hébergée : {} ({kilobytes} Ko)",
            picture.file_name
        ),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok((StatusCode::CREATED, Json(picture.shown(&api_url()))).into_response())
}

#[derive(Deserialize)]
pub struct MediaInPath {
    media_id: String,
}

/// `DELETE /api/admin/broadcast/media/{media_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(MediaInPath { media_id }): Path<MediaInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let removed = Entity::delete_by_id(media_id.as_str()).exec(db).await?;
    if removed.rows_affected == 0 {
        let why = t("api.broadcast_media_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }

    let decision = Decision {
        action: "broadcast.media.delete",
        target_type: Some(TARGET),
        target_id: Some(&media_id),
        summary: "Image de broadcast supprimée".to_string(),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
