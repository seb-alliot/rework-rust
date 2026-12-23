//! `GET /wellbeing/break-glass-logs`: who opened the cases in an emergency, or
//! asked to, and why.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::Cell;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::wellbeing_break_glass_log::{Column, Entity, Model},
    guild::access::InGuild,
};

const MOST_LISTED: u64 = 100;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team_or_director(&engine.db, member).await?;
    let accesses = Entity::find()
        .filter(Column::GuildId.eq(cell.guild_id()))
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_LISTED)
        .all(&engine.db)
        .await?;
    let logs: Vec<Value> = accesses.iter().map(shown).collect();
    Ok(Json(json!({ "logs": logs })).into_response())
}

fn shown(access: &Model) -> Value {
    json!({
        "id": access.id,
        "guildId": access.guild_id,
        "actorId": access.actor_id,
        "actorName": access.actor_name,
        "caseId": access.case_id,
        "subjectUserId": access.subject_user_id,
        "reason": access.reason,
        "status": access.status,
        "approvedById": access.approved_by_id,
        "approvedByName": access.approved_by_name,
        "decidedAt": access.decided_at.as_ref().map(iso_date),
        "endedById": access.ended_by_id,
        "endedByName": access.ended_by_name,
        "endedAt": access.ended_at.as_ref().map(iso_date),
        "expiresAt": iso_date(&access.expires_at),
        "createdAt": iso_date(&access.created_at),
    })
}
