//! `GET /wellbeing/cases/{case_id}`: what a case holds. Each opening is written in its
//! history.
use runique::prelude::*;

use crate::{
    Cell, Place,
    cases::{
        CaseInPath,
        case_record::{integrity, not_found},
        reading::{
            case_list::Wanted,
            openings,
            whole_case::{ShownWholeCase, WholeCase},
        },
    },
};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_support::wellbeing_case as case;
use entities_team::staff_absence::{self as absence, AbsenceStatus};
use guild_core::access::InGuild;
use runique::sea_orm::Condition;

/// What the history says of a reading under an emergency access.
const EMERGENCY: &str = "EMERGENCY";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenedAnswer<'a> {
    item: ShownWholeCase<'a>,
    /// Whether its history is whole: `ok`, `partial` or `broken`.
    integrity: &'static str,
    assignee_absence: Option<Away>,
}

/// Who follows the case is away.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Away {
    /// `None` without a date of return.
    until: Option<IsoDate>,
    /// Who is reminded in their place.
    backup_user_id: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
    Query(wanted): Query<Wanted>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_to_read(db, member).await?;
    let place = if wanted.is_for_bin(&cell) {
        Place::Bin
    } else {
        Place::Desk
    };
    let known = case::Entity::find_by_id(case_id.as_str())
        .filter(cell.cases_in(place))
        .filter(cell.opened_by_emergency())
        .count(db)
        .await?;
    if known == 0 {
        return Err(not_found());
    }

    let seen_as = (!cell.is_in_team).then_some(EMERGENCY);
    if openings::viewed(db, &cell, &case_id, seen_as).await? {
        if !cell.is_in_team {
            let details = format!("Accès d'urgence : dossier {case_id} ouvert.");
            let action = "Consultation Cellule de suivi";
            cell.noted(&engine, "Sécurité", action, &details).await;
        }
        openings::watch(&engine, &cell).await?;
    }
    let whole = WholeCase::read(db, &case_id).await?;
    let assignee = whole.case.assignee_id.as_deref();
    let opened = OpenedAnswer {
        item: whole.shown(),
        integrity: integrity(&whole.events),
        assignee_absence: away(db, &cell, assignee.filter(|id| !id.is_empty())).await?,
    };
    Ok(Json(opened).into_response())
}

/// Until when the one who follows the case is away, if they are.
// Bot: wellbeingAbsence.ts, `currentAbsence`.
async fn away(db: &ADb, cell: &Cell, assignee: Option<&str>) -> Result<Option<Away>, DbErr> {
    let Some(assignee) = assignee else {
        return Ok(None);
    };
    let now = now();
    let not_over = Condition::any()
        .add(absence::Column::IsIndefinite.eq(true))
        .add(absence::Column::EndDate.is_null())
        .add(absence::Column::EndDate.gt(now));
    let current = search!(absence::Entity =>
        GuildId eq cell.guild_id(),
        StaffUserId eq assignee,
        Status in ([AbsenceStatus::Approved, AbsenceStatus::Acknowledged]),
        IsVoid eq false,
        EndedAt isnull,
        StartDate lte now)
    .into_select()
    .filter(not_over)
    .one(db)
    .await?;
    let backup = cell.config.as_ref();
    let backup = backup.and_then(|config| config.backup_user_id.clone());
    Ok(current.map(|absence| Away {
        until: absence
            .end_date
            .filter(|_| !absence.is_indefinite)
            .map(IsoDate),
        backup_user_id: backup.filter(|id| !id.is_empty() && id != assignee),
    }))
}
