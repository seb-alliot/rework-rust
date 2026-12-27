//! `GET /wellbeing/break-glass-logs`: who opened the cases in an emergency, or
//! asked to, and why.
use runique::prelude::Serialize;
use runique::prelude::*;

use crate::Cell;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_support::wellbeing_break_glass_log::{Column, Entity, Model};
use guild_core::access::InGuild;

const MOST_LISTED: u64 = 100;

#[derive(Serialize)]
pub struct LogsAnswer<'a> {
    pub logs: Vec<ShownAccess<'a>>,
}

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
    let logs: Vec<_> = accesses.iter().map(ShownAccess::from).collect();
    Ok(Json(LogsAnswer { logs }).into_response())
}

/// An access asked for in an emergency.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAccess<'a> {
    id: &'a str,
    guild_id: &'a str,
    actor_id: &'a str,
    actor_name: &'a str,
    case_id: Option<&'a str>,
    subject_user_id: Option<&'a str>,
    reason: &'a str,
    status: &'a str,
    approved_by_id: Option<&'a str>,
    approved_by_name: Option<&'a str>,
    decided_at: Option<IsoDate>,
    ended_by_id: Option<&'a str>,
    ended_by_name: Option<&'a str>,
    ended_at: Option<IsoDate>,
    expires_at: IsoDate,
    created_at: IsoDate,
}

impl<'a> From<&'a Model> for ShownAccess<'a> {
    fn from(access: &'a Model) -> Self {
        Self {
            id: &access.id,
            guild_id: &access.guild_id,
            actor_id: &access.actor_id,
            actor_name: &access.actor_name,
            case_id: access.case_id.as_deref(),
            subject_user_id: access.subject_user_id.as_deref(),
            reason: &access.reason,
            status: &access.status,
            approved_by_id: access.approved_by_id.as_deref(),
            approved_by_name: access.approved_by_name.as_deref(),
            decided_at: access.decided_at.map(IsoDate),
            ended_by_id: access.ended_by_id.as_deref(),
            ended_by_name: access.ended_by_name.as_deref(),
            ended_at: access.ended_at.map(IsoDate),
            expires_at: IsoDate(access.expires_at),
            created_at: IsoDate(access.created_at),
        }
    }
}
