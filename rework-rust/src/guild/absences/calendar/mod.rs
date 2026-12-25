//! `/api/dashboard/guilds/{guild_id}/absences/calendar-data`: what the
//! planning shows between two dates: absences, time spent in voice, meetings,
//! calls and tasks. Each list is read alone, and comes empty when it fails.
mod staff_duties;

use std::future::Future;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::Condition;

use super::{Doing, enter, rows, staff_by_id};
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_blacklist as blacklist,
    staff_voice_session as voice_session,
};
use guild_core::{access::Own, network::data_server};
use sea_query::{Query as Statement, SelectStatement};
use staff_duties::{calls, meetings, tasks};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    start: String,
    end: String,
    /// Members of the staff, separated by commas: only what is theirs.
    staff_ids: String,
}

/// What every list is cut to.
#[derive(Clone, Copy)]
struct Period<'a> {
    data_id: &'a str,
    start: NaiveDateTime,
    end: NaiveDateTime,
    /// Nobody in particular when empty.
    staff_ids: &'a [&'a str],
}

/// `GET /absences/calendar-data?start=&end=&staffIds=`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    if asked.start.is_empty() || asked.end.is_empty() {
        return Err(refused("api.calendar_period_missing"));
    }
    let (Some(start), Some(end)) = (date_in(&asked.start), date_in(&asked.end)) else {
        return Err(refused("api.calendar_period_invalid"));
    };
    if end < start {
        return Err(refused("api.calendar_period_invalid"));
    }
    let data_id = data_server(db, &member.guild_id).await;
    let staff_ids: Vec<&str> = if asked.staff_ids.is_empty() {
        Vec::new()
    } else {
        asked.staff_ids.split(',').collect()
    };
    let period = Period {
        data_id: &data_id,
        start,
        end,
        staff_ids: &staff_ids,
    };

    let (absences, voice_sessions, meetings, calls, tasks) = tokio::join!(
        tolerated("absences", absences(db, period)),
        tolerated("sessions vocales", voice_sessions(db, period)),
        tolerated("réunions", meetings(db, period)),
        tolerated("appels", calls(db, period)),
        tolerated("tâches", tasks(db, period)),
    );
    Ok(Json(json!({
        "absences": absences,
        "voiceSessions": voice_sessions,
        "meetings": meetings,
        "calls": calls,
        "tasks": tasks,
    }))
    .into_response())
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

async fn tolerated(
    name: &str,
    list: impl Future<Output = Result<Vec<Value>, DbErr>>,
) -> Vec<Value> {
    list.await.unwrap_or_else(|error| {
        tracing::warn!(%error, list = name, "liste du planning illisible");
        Vec::new()
    })
}

/// The members of the staff under an active blacklisting: the planning shows
/// nothing of theirs.
pub(super) fn blacklisted() -> SelectStatement {
    Statement::select()
        .column(blacklist::Column::StaffUserId)
        .from(blacklist::Entity)
        .and_where(blacklist::Column::IsActive.eq(true))
        .to_owned()
}

/// The absences that touch the period, unless refused, canceled or ended.
async fn absences(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
    let mut absences = absence::Entity::find()
        .filter(absence::Column::GuildId.eq(period.data_id))
        .filter(absence::Column::Status.is_in([
            AbsenceStatus::Approved,
            AbsenceStatus::Acknowledged,
            AbsenceStatus::Pending,
        ]))
        .filter(absence::Column::StartDate.lte(period.end))
        .filter(
            Condition::any()
                .add(absence::Column::EndDate.gte(period.start))
                .add(absence::Column::IsIndefinite.eq(true)),
        )
        .filter(absence::Column::StaffUserId.not_in_subquery(blacklisted()));
    if !period.staff_ids.is_empty() {
        absences =
            absences.filter(absence::Column::StaffUserId.is_in(period.staff_ids.iter().copied()));
    }
    let absences = absences.all(db).await?;
    let staff = staff_by_id(
        db,
        absences
            .iter()
            .map(|absence| absence.staff_user_id.as_str()),
    )
    .await?;
    Ok(absences
        .iter()
        .map(|absence| {
            let mut shown = rows::absence(absence);
            shown["staffMember"] = staff
                .get(&absence.staff_user_id)
                .map(rows::staff_member)
                .into();
            shown
        })
        .collect())
}

async fn voice_sessions(db: &ADb, period: Period<'_>) -> Result<Vec<Value>, DbErr> {
    let mut sessions = voice_session::Entity::find()
        .filter(voice_session::Column::GuildId.eq(period.data_id))
        .filter(voice_session::Column::JoinedAt.between(period.start, period.end))
        .filter(voice_session::Column::StaffUserId.not_in_subquery(blacklisted()));
    if !period.staff_ids.is_empty() {
        sessions = sessions
            .filter(voice_session::Column::StaffUserId.is_in(period.staff_ids.iter().copied()));
    }
    let sessions = sessions.all(db).await?;
    let staff = staff_by_id(
        db,
        sessions
            .iter()
            .map(|session| session.staff_user_id.as_str()),
    )
    .await?;
    Ok(sessions
        .iter()
        .map(|session| {
            let mut shown = rows::voice_session(session);
            shown["staffMember"] = staff
                .get(&session.staff_user_id)
                .map(rows::staff_member)
                .into();
            shown
        })
        .collect())
}
