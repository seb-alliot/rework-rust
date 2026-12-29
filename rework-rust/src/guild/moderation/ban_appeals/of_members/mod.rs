//! `/api/public/appeal/{guild_id}`: what a member may contest, their appeal and their
//! answers to the staff.
// Bot: publicForms.ts, the appeals.
pub mod eligibility;
mod shown;
mod submission;

use std::sync::{Arc, LazyLock};

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use super::{more_info, server_rules::ServerRules};
use base_auth::{session::Session, signed_in::SignedIn};
use base_web::{
    limits::rate_limiter,
    request::{GuildInPath, JsonBody, VisitorIp},
    response::Failure,
};
use base_writing::sent_values::text;
use guild_core::public_page::{admit, known_id};

pub use shown::shown;
use submission::Sent;

static SENT: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(5, 60));

/// The rules of a server that takes appeals.
pub(super) async fn open_rules(db: &ADb, guild_id: &str) -> Result<ServerRules, Failure> {
    let rules = ServerRules::of(db, guild_id).await?;
    if rules.is_open() {
        return Ok(rules);
    }
    let why = t("api.appeals_closed");
    Err(Failure::refused(StatusCode::NOT_FOUND, &why))
}

fn signed_in(member: Option<Arc<Session>>, why: &str) -> Result<Arc<Session>, Failure> {
    member.ok_or_else(|| Failure::refused(StatusCode::UNAUTHORIZED, &t(why)))
}

fn session_of(member: Result<SignedIn, Response>) -> Option<Arc<Session>> {
    member.ok().map(|SignedIn(session)| session)
}

/// `GET /api/public/appeal/{guild_id}`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    member: Result<SignedIn, Response>,
) -> Result<Response, Failure> {
    let guild_id = known_id(guild_id)?;
    let member = session_of(member);
    let shown = shown(&engine.db, &guild_id, member.as_deref()).await?;
    Ok(Json(shown).into_response())
}

/// `POST /api/public/appeal/{guild_id}/submit`
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    visitor: VisitorIp,
    member: Result<SignedIn, Response>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let id = take(&engine.db, guild_id, &visitor, session_of(member), &body).await?;
    Ok((StatusCode::CREATED, Json(json!({ "ok": true, "id": id }))).into_response())
}

/// `POST /api/public/appeal/{guild_id}/info-response`
pub async fn send_answer(
    Extension(engine): Extension<AEngine>,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    visitor: VisitorIp,
    member: Result<SignedIn, Response>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    take_answer(&engine.db, guild_id, &visitor, session_of(member), &body).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Takes the appeal a visitor sent, and gives its identifier.
pub async fn take(
    db: &ADb,
    guild_id: Option<String>,
    visitor: &VisitorIp,
    member: Option<Arc<Session>>,
    body: &Value,
) -> Result<String, Failure> {
    admit(&SENT, visitor, "api.too_many_requests_minute")?;
    let guild_id = known_id(guild_id)?;
    let session = signed_in(member, "api.appeal_sign_in")?;
    let rules = open_rules(db, &guild_id).await?;
    submission::submit(db, &guild_id, &rules, &session, &Sent::read(body)?).await
}

/// Gives the staff the `response` a visitor sent to their question.
pub async fn take_answer(
    db: &ADb,
    guild_id: Option<String>,
    visitor: &VisitorIp,
    member: Option<Arc<Session>>,
    body: &Value,
) -> Result<(), Failure> {
    admit(&SENT, visitor, "api.too_many_requests_minute")?;
    let guild_id = known_id(guild_id)?;
    let session = signed_in(member, "api.appeal_answer_sign_in")?;
    let response = text(body.get("response"));
    if response.is_empty() {
        let why = t("api.appeal_answer_missing");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    more_info::answer(db, &guild_id, &session.user_id, response).await
}
