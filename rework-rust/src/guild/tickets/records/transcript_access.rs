//! `GET /api/public/transcripts/{transcript_id}/access`: a link signed for an
//! hour to the record of a closed ticket, for the staff of its server and for
//! who took part in the ticket. The dashboard may be closed to them.
use std::sync::Arc;

use runique::sea_orm::Condition;
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
    utils::aliases::ADb,
};

use super::transcripts::{TranscriptInPath, is_transcript_id};
use base_auth::{session::Session, signed_in::SignedIn};
use base_security::signed_links::sign_for;
use base_web::response::Failure;
use entities_support::{ticket, transcript};
use guild_core::{
    access::{self, InGuild},
    features::sections::Sections,
};

const TICKETS: &str = "tickets";
const SECONDS_SIGNED: i64 = 3600;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(TranscriptInPath { transcript_id }): Path<TranscriptInPath>,
    signed_in: Result<SignedIn, Response>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let refused = |status, key| Failure::refused(status, &t(key));
    if !is_transcript_id(&transcript_id) {
        let key = "api.transcript_id_invalid";
        return Err(refused(StatusCode::BAD_REQUEST, key));
    }
    let Ok(member) = signed_in else {
        let key = "api.transcript_sign_in";
        return Err(refused(StatusCode::UNAUTHORIZED, key));
    };
    let kept: Option<(String, String)> = transcript::Entity::find_by_id(transcript_id.as_str())
        .select_only()
        .columns([transcript::Column::GuildId, transcript::Column::Format])
        .into_tuple()
        .one(db)
        .await?;
    let Some((guild_id, format)) = kept else {
        return Err(refused(StatusCode::NOT_FOUND, "api.transcript_not_found"));
    };
    let may_read = took_part(db, &guild_id, &transcript_id, &member.0.user_id).await?
        || is_open_to_staff(db, guild_id, member).await?;
    if !may_read {
        return Err(refused(StatusCode::FORBIDDEN, "api.transcript_closed"));
    }

    let signed = sign_for(SECONDS_SIGNED, |end| format!("{transcript_id}:{end}"));
    let Some((end, signature)) = signed else {
        let key = "api.internal_error";
        return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, key));
    };
    let link = format!("/api/public/transcripts/{transcript_id}?expires={end}&sig={signature}");
    Ok(Json(json!({ "format": format, "signedUrl": link })).into_response())
}

/// Whether the member opened, took or closed the ticket of the transcript.
async fn took_part(
    db: &ADb,
    guild_id: &str,
    transcript_id: &str,
    user_id: &str,
) -> Result<bool, DbErr> {
    let theirs = Condition::any()
        .add(ticket::Column::UserId.eq(user_id))
        .add(ticket::Column::ClaimedById.eq(user_id))
        .add(ticket::Column::ClosedById.eq(user_id));
    let tickets = search!(ticket::Entity => TranscriptId eq transcript_id, GuildId eq guild_id)
        .filter(theirs)
        .count(db)
        .await?;
    Ok(tickets > 0)
}

/// Whether the dashboard of the server and its tickets are open to the member.
/// A server Discord doesn't tell about has no staff to recognize.
async fn is_open_to_staff(
    db: &ADb,
    guild_id: String,
    SignedIn(session): SignedIn,
) -> Result<bool, Failure> {
    match sees_tickets(db, guild_id, session).await {
        Err(cause @ Failure::Db(_)) => Err(cause),
        Err(_) => {
            tracing::warn!("accès du staff à une transcription illisible");
            Ok(false)
        }
        known => known,
    }
}

async fn sees_tickets(db: &ADb, guild_id: String, session: Arc<Session>) -> Result<bool, Failure> {
    let Some(access) = access::resolve(db, &guild_id, &session.user_id).await? else {
        return Ok(false);
    };
    let member = InGuild {
        session,
        guild_id,
        access,
    };
    let sections = Sections::of_any_module(db, &member).await?;
    Ok(sections.rights(TICKETS).can_view)
}
