//! `GET /raid-protection/invite-requests`: the invitations members asked for,
//! the latest first. Approving one recreates it on Discord: the bot does it.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Doing, MOST_LISTED, enter};
use crate::{
    common::{format::iso_date, response::Failure},
    entities::invite_approval_request::{Column, Entity, Model},
    guild::access::Own,
};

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

    let requests: Vec<Value> = requests.iter().map(shown).collect();
    Ok(Json(json!({ "requests": requests })).into_response())
}

fn shown(request: &Model) -> Value {
    json!({
        "id": request.id,
        "guildId": request.guild_id,
        "creatorId": request.creator_id,
        "channelId": request.channel_id,
        "inviteCode": request.invite_code,
        "maxUses": request.max_uses,
        "maxAgeSec": request.max_age_sec,
        "temporary": request.temporary,
        "status": request.status,
        "handledById": request.handled_by_id,
        "handledAt": request.handled_at.as_ref().map(iso_date),
        "approvedInviteCode": request.approved_invite_code,
        "createdAt": iso_date(&request.created_at),
    })
}
