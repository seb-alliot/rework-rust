//! `/absent terminer`: by whoever is away, or by the superior they told.
use runique::prelude::*;

use discord_shared::{checks::failures::Failed, sending::calls::CommandCall};
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_member as staff,
};
use guild_absences::{Changed, Decision, change};
use guild_core::network::data_server;

use guild_staff_file::{Team, line_of};

use crate::command::{refuse, told_done};

/// The statuses of an absence that still counts.
pub const OPEN: [AbsenceStatus; 3] = [
    AbsenceStatus::Pending,
    AbsenceStatus::Acknowledged,
    AbsenceStatus::Approved,
];

pub async fn end(call: &CommandCall, team: &Team) -> Result<(), Failed> {
    let db = &call.engine.db;
    let chosen = call
        .member("staff")
        .map(|member| member.user.id.to_string());
    let away_id = chosen.as_deref().unwrap_or(&call.user_id);
    let Some(away) = line_of(team, away_id).await? else {
        return refuse(call, "notfound").await;
    };

    let data_id = data_server(db, &team.guild_id).await;
    let absences = absence::Entity::find()
        .filter(absence::Column::GuildId.eq(data_id))
        .find_also_related(staff::Entity);
    let absences = match call.text("absence_id") {
        Some(id) => absences.filter(absence::Column::Id.eq(id)),
        None => absences
            .filter(absence::Column::StaffUserId.eq(away.id))
            .filter(absence::Column::Status.is_in(OPEN))
            .filter(absence::Column::EndedAt.is_null())
            .order_by_desc(absence::Column::StartDate),
    };
    let Some((absence, Some(away))) = absences.one(db).await? else {
        return refuse(call, "none").await;
    };

    let is_superior =
        |absence: &absence::Model| absence.superior_user_id.as_deref() == Some(&*call.user_id);
    let may = |absence: &absence::Model| away.user_id == call.user_id || is_superior(absence);
    let decision = Decision {
        status: AbsenceStatus::Ended,
        by: &call.user_id,
        note: call.text("note"),
    };
    match change(&call.engine, &team.guild_id, &absence.id, &decision, may).await? {
        Changed::Now(..) => {}
        Changed::Refused => return refuse(call, "permission_denied").await,
        Changed::Unknown => return refuse(call, "none").await,
    }
    let values = [("userId", away.user_id.as_str()), ("id", &absence.id)];
    let answer = told_done(call, "closed_title", "closed_desc", &values).await;
    call.answer_privately(&answer).await
}
