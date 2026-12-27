//! `/api/dashboard/guilds/{guild_id}/absences/calendar-data`: what the
//! planning shows between two dates: absences, time spent in voice, meetings,
//! calls and tasks. Each list is read alone, and comes empty when it fails.
mod staff_duties;

use std::future::Future;

use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;

use super::{Doing, enter};
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_blacklist as blacklist,
    staff_member, staff_voice_session as voice_session,
};
use guild_core::{
    access::Own,
    network::data_server,
    staff_rows::{Absence, StaffMember, VoiceSession, staff_by_id},
};
use sea_query::{Query as Statement, SelectStatement};
use staff_duties::{CallInFull, MeetingInFull, TaskInFull, calls, meetings, tasks};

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
    Ok(Json(CalendarAnswer {
        absences: absences.shown(|absence| &absence.staff_user_id),
        voice_sessions: voice_sessions.shown(|session| &session.staff_user_id),
        meetings: meetings.shown(),
        calls: calls.shown(),
        tasks: tasks.shown(),
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CalendarAnswer<'a> {
    absences: Vec<WithMember<'a, Absence<'a>>>,
    voice_sessions: Vec<WithMember<'a, VoiceSession<'a>>>,
    meetings: Vec<MeetingInFull<'a>>,
    calls: Vec<CallInFull<'a>>,
    tasks: Vec<TaskInFull<'a>>,
}

/// The members of the staff some lines name, by their identifier.
type Staff = HashMap<String, staff_member::Model>;

fn shown_member<'a>(staff: &'a Staff, id: &str) -> Option<StaffMember<'a>> {
    staff.get(id).map(StaffMember::from)
}

/// A line with the member of the staff it is about.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WithMember<'a, Shown> {
    #[serde(flatten)]
    line: Shown,
    staff_member: Option<StaffMember<'a>>,
}

impl<'a, Shown> WithMember<'a, Shown> {
    fn of<Line>(line: &'a Line, staff: &'a Staff, id: &str) -> Self
    where
        Shown: From<&'a Line>,
    {
        Self {
            line: line.into(),
            staff_member: shown_member(staff, id),
        }
    }
}

/// Lines read with the members of the staff they are about.
struct Lines<Line> {
    lines: Vec<Line>,
    staff: Staff,
}

impl<Line> Default for Lines<Line> {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            staff: Staff::new(),
        }
    }
}

impl<Line> Lines<Line> {
    /// `about` tells whom each line is about.
    fn shown<'a, Shown: From<&'a Line>>(
        &'a self,
        about: fn(&Line) -> &str,
    ) -> Vec<WithMember<'a, Shown>> {
        let lines = self.lines.iter();
        lines
            .map(|line| WithMember::of(line, &self.staff, about(line)))
            .collect()
    }
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

async fn tolerated<List: Default>(
    name: &str,
    list: impl Future<Output = Result<List, DbErr>>,
) -> List {
    list.await.unwrap_or_else(|error| {
        tracing::warn!(%error, list = name, "liste du planning illisible");
        List::default()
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
async fn absences(db: &ADb, period: Period<'_>) -> Result<Lines<absence::Model>, DbErr> {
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
    Ok(Lines {
        lines: absences,
        staff,
    })
}

async fn voice_sessions(
    db: &ADb,
    period: Period<'_>,
) -> Result<Lines<voice_session::Model>, DbErr> {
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
    Ok(Lines {
        lines: sessions,
        staff,
    })
}
