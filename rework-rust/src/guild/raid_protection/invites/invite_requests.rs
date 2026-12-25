//! `GET /raid-protection/invite-requests`: the invitations members asked for,
//! the latest first. Approving one recreates it on Discord: the bot does it.
use runique::prelude::Serialize;
use runique::prelude::*;

use crate::{Doing, MOST_LISTED, enter};
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_protection::invite_approval_request::{Column, Entity, Model};
use guild_core::access::Own;

#[derive(Serialize)]
pub struct RequestsAnswer<'a> {
    pub requests: Vec<ShownRequest<'a>>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;

    // The invitations of a server stay its own in a network.
    let requests = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_LISTED)
        .all(db)
        .await?;

    let requests: Vec<_> = requests.iter().map(request_as_json).collect();
    Ok(Json(RequestsAnswer { requests }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRequest<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub creator_id: &'a str,
    pub channel_id: &'a str,
    pub invite_code: Option<&'a str>,
    pub max_uses: i32,
    pub max_age_sec: i32,
    pub temporary: bool,
    pub status: &'a str,
    pub handled_by_id: Option<&'a str>,
    pub handled_at: Option<String>,
    pub approved_invite_code: Option<&'a str>,
    pub created_at: String,
}

fn request_as_json(request: &Model) -> ShownRequest<'_> {
    ShownRequest {
        id: &request.id,
        guild_id: &request.guild_id,
        creator_id: &request.creator_id,
        channel_id: &request.channel_id,
        invite_code: request.invite_code.as_deref(),
        max_uses: request.max_uses,
        max_age_sec: request.max_age_sec,
        temporary: request.temporary,
        status: &request.status,
        handled_by_id: request.handled_by_id.as_deref(),
        handled_at: request.handled_at.as_ref().map(iso_date),
        approved_invite_code: request.approved_invite_code.as_deref(),
        created_at: iso_date(&request.created_at),
    }
}
