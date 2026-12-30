//! `/api/dashboard/guilds/{guild_id}/sanctions/evidence-files/{file_id}`: the
//! files attached to a sanction report as evidence. A file is read through a
//! link signed for an hour, which the public route checks.
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{
    axum::http::{HeaderValue, header},
    prelude::*,
    translation::{t, tf},
};

use base_redis::shared_with_bot::forget_server_at_once;
use base_security::{
    node_base64::bytes_in,
    signed_links::{Signed, end_of, framed_by_dashboard, signature},
};
use base_settings::SETTINGS;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values;
use entities_sanctions::{
    sanction,
    sanction_evidence_file::{ActiveModel, Column, Entity},
};
use guild_core::{
    access::{InGuild, Own},
    features::sections::Sections,
    hold_server,
    network::data_server_of,
};

pub(super) const SANCTIONS: &str = "sanctions";
const SECONDS_SIGNED: i64 = 3600;

const LARGEST_FILE: usize = 10 * 1024 * 1024;
/// What all the evidence of a server may weigh.
const LARGEST_TOTAL: i64 = 50 * 1024 * 1024;
const MOST_FILES: u64 = 6;
const USUAL_NAME: &str = "unnamed_file";

#[derive(Deserialize)]
pub struct FileInPath {
    pub(crate) file_id: String,
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.evidence_file_not_found"))
}

/// Whether the server holds the file. Its bytes stay in the database.
async fn is_held(db: &ADb, guild_id: &str, file_id: &str) -> Result<bool, DbErr> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let held: Option<String> = search!(Entity => Id eq file_id, GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::Id)
        .into_tuple()
        .one(db)
        .await?;
    Ok(held.is_some())
}

/// What is signed for `file_id` until `expires`. The word in front keeps the
/// signature from opening a ticket transcript of the same id.
pub(super) fn signed(file_id: &str, expires: i64) -> String {
    format!("evidence:{file_id}:{expires}")
}

pub(super) fn is_file_id(file_id: &str) -> bool {
    !file_id.is_empty()
        && file_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// `GET …/signed-url`.
pub async fn read_link(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FileInPath { file_id }): Path<FileInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, SANCTIONS).await?;
    if !is_file_id(&file_id) {
        let why = t("api.evidence_file_id_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    if !is_held(db, &member.guild_id, &file_id).await? {
        return Err(not_found());
    }
    let Some(secret) = SETTINGS.link_signing_secret.as_deref() else {
        tracing::warn!("lien signé impossible : ni TRANSCRIPT_SIGNING_SECRET ni JWT_SECRET");
        let why = t("api.evidence_link_failed");
        return Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why));
    };

    let expires = Utc::now().timestamp() + SECONDS_SIGNED;
    let signature = signature(secret, &signed(&file_id, expires));
    let link = format!("/api/public/sanction-evidence/{file_id}?expires={expires}&sig={signature}");
    Ok(Json(json!({ "signedUrl": link })).into_response())
}

/// Whether the bytes start as a file of the type `kind` does; `None` for a
/// type that isn't taken.
fn starts_as(bytes: &[u8], kind: &str) -> Option<bool> {
    let at = |start: usize, mark: &[u8]| {
        bytes
            .get(start..)
            .is_some_and(|bytes| bytes.starts_with(mark))
    };
    Some(match kind {
        "image/png" => at(0, b"\x89PNG"),
        "image/jpeg" => at(0, b"\xFF\xD8\xFF"),
        "image/gif" => at(0, b"GIF8"),
        "image/webp" => at(0, b"RIFF") && at(8, b"WEBP"),
        "application/pdf" => at(0, b"%PDF"),
        "video/mp4" => at(4, b"ftyp"),
        "video/webm" => at(0, b"\x1A\x45\xDF\xA3"),
        "video/quicktime" => at(4, b"ftyp") || at(4, b"moov") || at(4, b"mdat"),
        _ => return None,
    })
}

/// Refuses those who don't moderate sanctions.
pub async fn moderating(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, SANCTIONS).await?.rights(SANCTIONS);
    if member.access.can_manage_settings() || rights.can_moderate {
        return Ok(());
    }
    let why = t("api.sanctions_moderators_only");
    Err(Failure::refused(StatusCode::FORBIDDEN, &why))
}

/// `POST /sanctions/evidence-files`: a picture, a PDF or a short video sent in
/// base64, attached to a sanction or waiting for its report.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    moderating(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;

    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, why);
    let said = |name: &str| sent_values::text(body.get(name));
    let (sanction_id, name, kind) = (said("sanctionId"), said("fileName"), said("mimeType"));
    let encoded = body.get("data").and_then(Value::as_str).unwrap_or_default();
    if kind.is_empty() || encoded.is_empty() {
        return Err(refused(&t("api.evidence_file_missing_fields")));
    }
    if starts_as(&[], kind).is_none() {
        return Err(refused(&tf("api.evidence_file_type_refused", &[kind])));
    }
    let bytes = bytes_in(encoded);
    if bytes.len() > LARGEST_FILE {
        return Err(refused(&t("api.evidence_file_too_large")));
    }
    if starts_as(&bytes, kind) != Some(true) {
        return Err(refused(&tf("api.evidence_file_type_wrong", &[kind])));
    }

    let transaction = db.begin().await?;
    // The server is held meanwhile: two files at once could pass the limits.
    hold_server(&transaction, data_id.as_str()).await?;
    if !sanction_id.is_empty() {
        let known = search!(sanction::Entity => Id eq sanction_id, GuildId eq data_id.as_str())
            .into_select()
            .count(&transaction)
            .await?;
        if known == 0 {
            let why = t("api.evidence_sanction_not_found");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
        }
        let attached = search!(Entity => SanctionId eq sanction_id)
            .into_select()
            .count(&transaction)
            .await?;
        if attached >= MOST_FILES {
            return Err(refused(&t("api.evidence_files_too_many")));
        }
    }

    let total = Entity::find()
        .select_only()
        .column_as(Column::Size.sum(), "total")
        .filter(Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<Option<i64>>()
        .one(&transaction)
        .await?;
    // At most `LARGEST_FILE`.
    let size = bytes.len() as i32;
    if total.flatten().unwrap_or(0) + i64::from(size) > LARGEST_TOTAL {
        let why = json!({ "error": t("api.evidence_quota_exceeded"), "quotaExceeded": true });
        return Err(Failure::Refused(StatusCode::BAD_REQUEST, why));
    }

    // The bytes just sent aren't read back.
    let id = Uuid::now_v7().to_string();
    let row = ActiveModel {
        id: Set(id.clone()),
        guild_id: Set(data_id),
        sanction_id: Set((!sanction_id.is_empty()).then(|| sanction_id.to_string())),
        file_name: Set(if name.is_empty() { USUAL_NAME } else { name }.to_string()),
        mime_type: Set(kind.to_string()),
        size: Set(size),
        data: Set(bytes),
        uploaded_by_user_id: Set(member.session.user_id.clone()),
        ..Default::default()
    };
    Entity::insert(row)
        .exec_without_returning(&transaction)
        .await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(json!({ "ok": true, "id": id }))).into_response())
}

/// `DELETE`: for those who moderate sanctions.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FileInPath { file_id }): Path<FileInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    moderating(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(file_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_found());
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

#[derive(Deserialize)]
pub struct Wanted {
    /// Anything there has the browser save the file rather than show it.
    #[serde(default)]
    download: String,
}

/// `GET /api/public/sanction-evidence/{file_id}?expires=&sig=&download=`: the
/// file itself, which the dashboard shows in a frame.
pub async fn serve(
    Extension(engine): Extension<AEngine>,
    Path(FileInPath { file_id }): Path<FileInPath>,
    Query(sent): Query<Signed>,
    Query(wanted): Query<Wanted>,
) -> Result<Response, Failure> {
    let refused = |status: StatusCode, why: &str| Failure::refused(status, &t(why));
    if !is_file_id(&file_id) {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.evidence_file_id_invalid",
        ));
    }
    if sent.sig.is_empty() || sent.expires.is_empty() {
        return Err(refused(StatusCode::FORBIDDEN, "api.evidence_link_unsigned"));
    }
    if end_of(&sent.expires, &sent.sig, |end| signed(&file_id, end)).is_none() {
        return Err(refused(StatusCode::FORBIDDEN, "api.evidence_link_invalid"));
    }
    let file: Option<(String, String, Vec<u8>)> = Entity::find_by_id(file_id.as_str())
        .select_only()
        .columns([Column::FileName, Column::MimeType, Column::Data])
        .into_tuple()
        .one(&engine.db)
        .await?;
    let Some((name, kind, bytes)) = file else {
        return Err(refused(StatusCode::NOT_FOUND, "api.evidence_file_missing"));
    };

    // Printable ASCII only, without quotes: the bot replaces each UTF-16 unit.
    let name: String = name
        .encode_utf16()
        .map(|unit| match u8::try_from(unit) {
            Ok(byte @ 0x20..=0x7E) if !matches!(byte, b'"' | b'\\') => char::from(byte),
            _ => '_',
        })
        .collect();
    let mut response = framed_by_dashboard(bytes.into_response());
    let headers = response.headers_mut();
    if let Ok(kind) = HeaderValue::from_str(&kind) {
        headers.insert(header::CONTENT_TYPE, kind);
    }
    let shown = if wanted.download.is_empty() {
        "inline"
    } else {
        "attachment"
    };
    if let Ok(shown) = HeaderValue::from_str(&format!("{shown}; filename=\"{name}\"")) {
        headers.insert(header::CONTENT_DISPOSITION, shown);
    }
    Ok(response)
}
