//! `/api/dashboard/guilds/{guild_id}/sanctions/evidence-files/{file_id}`: the
//! files attached to a sanction report as evidence. A file is read through a
//! link signed for an hour, which the public route checks.
//!
//! Sending a file stays with the bot.
use runique::{
    hmac::{Hmac, KeyInit, Mac},
    prelude::*,
    translation::t,
    utils::aliases::ADb,
};
use serde_json::json;

use crate::{
    common::{crypto::hex, response::Failure},
    entities::sanction_evidence_file::{Column, Entity},
    guild::{
        access::{InGuild, Own},
        features::sections::Sections,
        network::data_server,
    },
    settings::SETTINGS,
};

const SANCTIONS: &str = "sanctions";
const SECONDS_SIGNED: i64 = 3600;

#[derive(Deserialize)]
pub struct FileInPath {
    file_id: String,
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.evidence_file_not_found"))
}

/// Whether the server holds the file. Its bytes stay in the database.
async fn is_held(db: &ADb, guild_id: &str, file_id: &str) -> Result<bool, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let held: Option<String> = Entity::find_by_id(file_id)
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    Ok(held.is_some())
}

/// What the public route expects for `file_id` until `expires`. The word in
/// front keeps the signature from opening a ticket transcript of the same id.
fn signature(secret: &str, file_id: &str, expires: i64) -> String {
    let mut signed =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    signed.update(format!("evidence:{file_id}:{expires}").as_bytes());
    hex(&signed.finalize().into_bytes())
}

/// `GET …/signed-url`.
pub async fn read_link(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FileInPath { file_id }): Path<FileInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, SANCTIONS).await?;
    let is_written_right = !file_id.is_empty()
        && file_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if !is_written_right {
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
    let signature = signature(secret, &file_id, expires);
    let link = format!("/api/public/sanction-evidence/{file_id}?expires={expires}&sig={signature}");
    Ok(Json(json!({ "signedUrl": link })).into_response())
}

/// `DELETE`: for those who moderate sanctions.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FileInPath { file_id }): Path<FileInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, SANCTIONS)
        .await?
        .rights(SANCTIONS);
    if !member.access.can_manage_settings() && !rights.can_moderate {
        let why = t("api.sanctions_moderators_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    if !is_held(db, &member.guild_id, &file_id).await? {
        return Err(not_found());
    }

    Entity::delete_by_id(file_id).exec(db).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
