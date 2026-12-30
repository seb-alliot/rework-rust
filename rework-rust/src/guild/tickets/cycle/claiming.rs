//! Who takes care of a ticket: taken by one of the staff, or given to the one
//! with the least to do.
use std::collections::{HashMap, HashSet};

use runique::sea_orm::{Condition, QueryTrait};
use runique::{prelude::*, translation::Lang};

use super::{
    Actor, NotDone, notices, quotas, roles::TicketRoles, said, said_with, settings_of, success,
    ticket_channel, welcome,
};
use crate::{
    handling::agents,
    records::journal::{self, Event},
    setup::settings::TicketSettings,
};
use base_database::{
    data_server::{data_server, data_server_of},
    db::now,
};
use base_discord::server_content::server::{self, Member};
use base_security::crypto::random_bytes;
use entities_support::ticket::{ActiveModel, Model, TicketStatus};
use entities_team::{
    staff_absence::{self as absence, AbsenceStatus},
    staff_member as staff, staff_role as grade,
};

/// Takes the ticket, by the rules of the server for one already taken. `is_admin`
/// goes over the comparison of grades.
// Bot: ticketActionsService.ts, `claimTicket`.
pub async fn claim(
    engine: &AEngine,
    ticket: Model,
    actor: &Actor<'_>,
    is_admin: bool,
) -> Result<Model, NotDone> {
    let db = &engine.db;
    let lang = journal::spoken(engine, &ticket.guild_id).await;
    let refused = |why: String| Err(NotDone::Refused(why));
    if !matches!(ticket.status, TicketStatus::Open | TicketStatus::Claimed) {
        return refused(said(&lang, "tkr_err_not_open"));
    }
    let settings = settings_of(engine, &ticket.guild_id, &lang, "tkr_err_not_open").await?;
    let can_be_taken_over = can_be_taken_over(&settings);
    if ticket.status == TicketStatus::Claimed {
        if !can_be_taken_over {
            let names = [&ticket.claimed_by_name, &ticket.claimed_by_id];
            let mut names = names.into_iter().flatten();
            let name = names.find(|name| !name.is_empty());
            let name = name.map_or("?", String::as_str);
            return refused(said_with(&lang, "tka_err_claimed", &[("name", name)]));
        }
        if ticket.claimed_by_id.as_deref() == Some(actor.id) {
            return refused(said(&lang, "tka_err_already_mine"));
        }
        let is_by_grade = settings.ticket_overclaim_permission == "SUPERIOR_OR_EQUAL";
        if is_by_grade && !is_admin && is_under_holder(db, &ticket, actor.id).await? {
            return refused(said(&lang, "tka_err_grade"));
        }
    }

    let was_locked = ticket.lock_until_claim;
    let mut claimed: ActiveModel = ticket.into();
    claimed.status = Set(TicketStatus::Claimed);
    claimed.claimed_by_id = Set(Some(actor.id.to_string()));
    claimed.claimed_by_name = Set(Some(actor.username.to_string()));
    claimed.lock_until_claim = Set(false);
    let ticket = claimed.update(db).await?;
    if was_locked {
        ticket_channel::set_writing(&ticket, &settings, &lang, false).await;
    }
    tell_in_channel(&ticket, actor, &lang, can_be_taken_over).await;
    let log_channel = settings.ticket_log_channel_id.as_deref();
    journal::tell(log_channel, &lang, &ticket, actor, Event::Claimed).await;
    Ok(ticket)
}

fn can_be_taken_over(settings: &TicketSettings) -> bool {
    settings.ticket_allow_overclaim && settings.ticket_overclaim_permission != "NONE"
}

/// Whether the member's grade is under the one of who has the ticket.
async fn is_under_holder(db: &ADb, ticket: &Model, user_id: &str) -> Result<bool, DbErr> {
    let holder = ticket.claimed_by_id.as_deref().unwrap_or_default();
    let levels = levels(db, &ticket.guild_id, [holder, user_id]).await?;
    let level = |id: &str| levels.get(id).copied().unwrap_or(0);
    Ok(level(user_id) < level(holder))
}

/// The level of the grade of each of these members, for those of the staff.
// Bot: ticketActionsService.ts, `staffLevel`.
async fn levels(
    db: &ADb,
    guild_id: &str,
    user_ids: [&str; 2],
) -> Result<HashMap<String, i32>, DbErr> {
    let data_id = data_server_of(db, guild_id, staff::Entity).await;
    let data_id = data_id.as_str();
    let held: Vec<(String, String)> = staff::Entity::find()
        .select_only()
        .columns([staff::Column::UserId, staff::Column::Grade])
        .filter(staff::Column::GuildId.eq(data_id))
        .filter(staff::Column::UserId.is_in(user_ids))
        .filter(agents::is_staff(data_id))
        .into_tuple()
        .all(db)
        .await?;
    let names = held.iter().map(|(_, grade)| grade.as_str());
    let grades: HashMap<String, i32> = grade::Entity::find()
        .select_only()
        .columns([grade::Column::Name, grade::Column::Level])
        .filter(grade::Column::GuildId.eq(data_id))
        .filter(grade::Column::Enabled.eq(true))
        .filter(grade::Column::Name.is_in(names))
        .into_tuple::<(String, i32)>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    let levels = held.into_iter().filter_map(|(user_id, grade)| {
        let level = grades.get(&grade)?;
        Some((user_id, *level))
    });
    Ok(levels.collect())
}

async fn tell_in_channel(ticket: &Model, actor: &Actor<'_>, lang: &Lang, can_be_taken_over: bool) {
    let channel = match &ticket.channel_id {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let Some(channel) = channel.filter(|channel| channel.is_text()) else {
        return;
    };
    welcome::claim_welcome(&channel.id, ticket, lang, actor, can_be_taken_over).await;
    let title = said(lang, "tka_claim_title");
    let notice = said_with(lang, "tka_claim_notice", &[("name", actor.username)]);
    notices::announce_claim(&channel.id, success(title, notice).await, None).await;
}

/// Gives a new ticket to the one of its staff with the fewest, when the server asked
/// for it. Those absent, and those already full, are left out; without anyone, the
/// ticket stays free. A failure is only logged: the ticket is there.
// Bot: ticketAutoAssignService.ts.
pub(super) async fn give_to_someone(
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
    let members = server::all_members(&ticket.guild_id).await?;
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
        absent(db, &ticket.guild_id, &ids),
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
async fn absent(db: &ADb, guild_id: &str, user_ids: &[&str]) -> Result<HashSet<String>, DbErr> {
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
