//! `DELETE /tickets/transcripts/{transcript_id}`: the record kept of a
//! closed ticket. Reading one rebuilds the conversation as the bot stored
//! it, which the bot still does.
use runique::{prelude::*, translation::t};
use serde_json::json;

use super::enter;
use crate::{
    common::response::Failure,
    entities::transcript::{Column, Entity},
    guild::access::InGuild,
};

#[derive(Deserialize)]
pub struct TranscriptInPath {
    transcript_id: String,
}

/// Letters, digits, `_` and `-`: what the bot names a transcript with.
pub(super) fn is_transcript_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == b'_' || letter == b'-')
}

/// `DELETE /tickets/transcripts/{transcript_id}`. For administrators.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TranscriptInPath { transcript_id }): Path<TranscriptInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    if !is_transcript_id(&transcript_id) {
        let why = t("api.transcript_id_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(transcript_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.transcript_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    Ok(Json(json!({ "ok": true })).into_response())
}
