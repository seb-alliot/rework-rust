//! `GET /wellbeing/break-glass-logs`: who opened the cases in an emergency, or
//! asked to, and why.
use runique::prelude::Serialize;
use runique::prelude::*;

use crate::Cell;
use base::common::{web::response::Failure, writing::format::iso_date};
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
    let logs: Vec<_> = accesses.iter().map(access_as_json).collect();
    Ok(Json(LogsAnswer { logs }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAccess<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub actor_id: &'a str,
    pub actor_name: &'a str,
    pub case_id: Option<&'a str>,
    pub subject_user_id: Option<&'a str>,
    pub reason: &'a str,
    pub status: &'a str,
    pub approved_by_id: Option<&'a str>,
    pub approved_by_name: Option<&'a str>,
    pub decided_at: Option<String>,
    pub ended_by_id: Option<&'a str>,
    pub ended_by_name: Option<&'a str>,
    pub ended_at: Option<String>,
    pub expires_at: String,
    pub created_at: String,
}

fn access_as_json(access: &Model) -> ShownAccess<'_> {
    ShownAccess {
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
        decided_at: access.decided_at.as_ref().map(iso_date),
        ended_by_id: access.ended_by_id.as_deref(),
        ended_by_name: access.ended_by_name.as_deref(),
        ended_at: access.ended_at.as_ref().map(iso_date),
        expires_at: iso_date(&access.expires_at),
        created_at: iso_date(&access.created_at),
    }
}
