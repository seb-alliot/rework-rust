//! `GET /api/public/sanction-evidence/{file_id}/access?share=`: a link to the
//! evidence of a sanction, for who may read the sanctions of its server and
//! for who holds a link they share for a week.
use runique::{prelude::*, translation::t};

use super::evidence_files::{FileInPath, SANCTIONS, is_file_id, signed};
use base_auth::signed_in::SignedIn;
use base_security::signed_links::{end_of, sign_for};
use base_web::response::Failure;
use entities_sanctions::sanction_evidence_file::{Column, Entity};
use guild_core::{
    access::{self, InGuild},
    features::sections::Sections,
};

const SECONDS_SIGNED: i64 = 3600;
const SECONDS_SHARED: i64 = 7 * 86_400;

#[derive(Deserialize)]
pub struct Asked {
    /// `{end}.{signature}`: a robot is given the address without its `&`.
    #[serde(default)]
    pub share: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EvidenceLink {
    signed_url: String,
    /// What the staff may add to the address of the page to share it.
    share: Option<String>,
    file_name: String,
    mime_type: String,
    size: i32,
}

fn link_of(file_id: &str, end: impl std::fmt::Display, signature: &str) -> String {
    format!("/api/public/sanction-evidence/{file_id}?expires={end}&sig={signature}")
}

/// The link to the file when `share` was signed for it and still holds.
pub fn shared_link(file_id: &str, share: &str) -> Option<String> {
    let (end, signature) = share.split_once('.')?;
    let is_end = !end.is_empty() && end.bytes().all(|digit| digit.is_ascii_digit());
    if !is_end {
        return None;
    }
    let end = end_of(end, signature, |end| signed(file_id, end))?;
    Some(link_of(file_id, end, signature))
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(FileInPath { file_id }): Path<FileInPath>,
    Query(asked): Query<Asked>,
    signed_in: Result<SignedIn, Response>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let refused = |status, key| Failure::refused(status, &t(key));
    if !is_file_id(&file_id) {
        let key = "api.evidence_file_id_invalid";
        return Err(refused(StatusCode::BAD_REQUEST, key));
    }
    let shared = asked.share.and_then(|share| shared_link(&file_id, &share));
    if shared.is_none() && signed_in.is_err() {
        let key = "api.evidence_sign_in";
        return Err(refused(StatusCode::UNAUTHORIZED, key));
    }

    let kept: Option<(String, String, String, i32)> = Entity::find_by_id(file_id.as_str())
        .select_only()
        .columns([
            Column::GuildId,
            Column::FileName,
            Column::MimeType,
            Column::Size,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((guild_id, file_name, mime_type, size)) = kept else {
        return Err(refused(StatusCode::NOT_FOUND, "api.evidence_file_missing"));
    };
    let answer = |signed_url, share| {
        let link = EvidenceLink {
            signed_url,
            share,
            file_name,
            mime_type,
            size,
        };
        Ok(Json(link).into_response())
    };
    if let Some(link) = shared {
        return answer(link, None);
    }

    let closed = || refused(StatusCode::FORBIDDEN, "api.evidence_closed");
    let Ok(SignedIn(session)) = signed_in else {
        return Err(closed());
    };
    let access = access::resolve(db, &guild_id, &session.user_id).await?;
    let member = InGuild {
        access: access.ok_or_else(closed)?,
        session,
        guild_id,
    };
    match Sections::of(db, &member, SANCTIONS).await {
        Err(Failure::Refused(..)) => return Err(closed()),
        known => known?,
    };
    let sign = |seconds| {
        let link = sign_for(seconds, |end| signed(&file_id, end));
        link.ok_or_else(|| refused(StatusCode::INTERNAL_SERVER_ERROR, "api.internal_error"))
    };
    let (end, signature) = sign(SECONDS_SIGNED)?;
    let (shared_until, share) = sign(SECONDS_SHARED)?;
    let share = format!("{shared_until}.{share}");
    answer(link_of(&file_id, end, &signature), Some(share))
}
