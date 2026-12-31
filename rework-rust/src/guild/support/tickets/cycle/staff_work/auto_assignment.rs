//! Giving a ticket to the one of its staff with the least to do.
// Bot: ticketAutoAssignService.ts.
use std::collections::HashSet;

use runique::{
    prelude::*,
    sea_orm::{Condition, QueryTrait},
};

use crate::{
    cycle::{
        Actor, NotDone,
        finding::home_of,
        limits::quotas,
        staff_work::{claiming::claim, roles::TicketRoles},
    },
    handling::agents,
    setup::settings::TicketSettings,
};
use base_database::{data_server::data_server, db::now};
use base_discord::server_content::server::{self, Member};
use base_security::crypto::random_bytes;
use entities_support::ticket::{Model, TicketStatus};
use entities_team::{
    staff_absence::{self as absence, AbsenceStatus},
    staff_member as staff,
};

/// Gives a new ticket to the one of its staff with the fewest, when the server asked
/// for it. Those absent, and those already full, are left out; without anyone, the
/// ticket stays free. A failure is only logged: the ticket is there.
pub(in crate::cycle) async fn give_to_someone(
    engine: &AEngine,
    ticket: Model,
    settings: &TicketSettings,
) -> Model {
    if ticket.status != TicketStatus::Open
        || ticket.staff_server_guild_id.is_some()
        || !settings.ticket_auto_assign_enabled
    {
        return ticket;
    }
    let chosen = match least_busy(&engine.db, &ticket, settings).await {
        Ok(Some(chosen)) => chosen,
        Ok(None) => return ticket,
        Err(why) => {
            tracing::error!(%why, "attribution automatique d'un ticket impossible");
            return ticket;
        }
    };
    let actor = Actor {
        id: &chosen.0,
        username: &chosen.1,
    };
    match claim(engine, ticket.clone(), &actor, true).await {
        Ok(claimed) => claimed,
        Err(why) => {
            tracing::error!(%why, "attribution automatique d'un ticket impossible");
            ticket
        }
    }
}

/// The identifier and the name of the one to give the ticket to.
async fn least_busy(
    db: &ADb,
    ticket: &Model,
    settings: &TicketSettings,
) -> Result<Option<(String, String)>, NotDone> {
    let (type_id, kept) = (
        ticket.ticket_type_id.as_deref(),
        ticket.staff_role_id.as_deref(),
    );
    let roles = TicketRoles::of(settings, type_id, kept).staff;
    if roles.is_empty() {
        return Ok(None);
    }
    let members = server::all_members(home_of(ticket)).await?;
    let is_candidate = |member: &&Member| {
        !member.user.bot
            && member.id() != ticket.user_id
            && roles.iter().any(|role| member.has_role(role))
    };
    let candidates: Vec<&Member> = members.iter().filter(is_candidate).collect();
    if candidates.is_empty() {
        return Ok(None);
    }

    let ids: Vec<&str> = candidates.iter().map(|member| member.id()).collect();
    let (absent, loads) = tokio::try_join!(
        absent(db, home_of(ticket), &ids),
        agents::loads(db, &ticket.guild_id),
    )?;
    let load = |member: &Member| loads.get(member.id()).copied().unwrap_or(0);
    let mut free: Vec<&Member> = candidates
        .into_iter()
        .filter(|member| !absent.contains(member.id()))
        .filter(|member| !quotas::is_full(settings, member.role_ids(), load(member)))
        .collect();
    let Some(least) = free.iter().map(|member| load(member)).min() else {
        return Ok(None);
    };
    free.retain(|member| load(member) == least);
    // Drawn among equals, or the same one would always get it.
    let drawn = random_bytes::<8>().map_or(0, u64::from_le_bytes) as usize % free.len();
    let chosen = free.get(drawn);
    Ok(chosen.map(|member| (member.id().to_string(), member.user.username.clone())))
}

/// Those of `user_ids` who are absent now: an absence accepted, or only taken note
/// of, which covers this moment.
// Bot: absenceStatus.ts, `absentUserIds`.
pub async fn absent(db: &ADb, guild_id: &str, user_ids: &[&str]) -> Result<HashSet<String>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let now = now();
    let still_runs = Condition::any()
        .add(absence::Column::IsIndefinite.eq(true))
        .add(absence::Column::EndDate.gte(now));
    let absences = absence::Entity::find()
        .select_only()
        .column(absence::Column::StaffUserId)
        .filter(absence::Column::GuildId.eq(data_id))
        .filter(absence::Column::IsVoid.eq(false))
        .filter(
            absence::Column::Status.is_in([AbsenceStatus::Approved, AbsenceStatus::Acknowledged]),
        )
        .filter(absence::Column::StartDate.lte(now))
        .filter(still_runs)
        .into_query();
    let rows: Vec<String> = staff::Entity::find()
        .select_only()
        .column(staff::Column::UserId)
        .filter(staff::Column::UserId.is_in(user_ids.iter().copied()))
        .filter(staff::Column::Id.in_subquery(absences))
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows.into_iter().collect())
}
