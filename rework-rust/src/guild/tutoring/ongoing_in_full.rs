//! `GET /tutoring/apprentice-progress` and `GET /tutoring/tutor-dashboard`:
//! the ongoing tutorings in full, with every objective, the reports, the
//! voice time of the newcomer and their coming absences.
use runique::prelude::{Serialize, serde_json::json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::{
    Doing, by_owner, enter,
    objectives::ShownObjective,
    overview::applies_to,
    staff_line,
    trial_periods::{ShownPeriod, ShownReport, people_of},
};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_servers::member_profile as profile;
use entities_team::{
    mentor_report as report, staff_absence as absence, staff_member, testing_period as period,
    testing_period::TestingPeriodStatus, tutoring_checklist_progress as progress,
    tutoring_item as objective, tutoring_log as log,
};
use guild_core::{
    access::InGuild,
    staff_rows::{Absence, StaffMember, staff_by_id},
};

/// The state of an objective nobody touched yet.
const UNCHECKED: &str = "UNCHECKED";

/// What one of the two readers adds to a tutoring.
struct Shows {
    newcomer: bool,
    /// Every report, or only the latest.
    every_report: bool,
    logs: bool,
    /// The coming absences listed at most.
    absences: usize,
    /// Whether an absence without an end counts as coming.
    open_ended_absences: bool,
}

#[derive(Serialize)]
struct ProgressAnswer<'a> {
    progress: Option<TutoringInFull<'a>>,
}

#[derive(Serialize)]
struct ApprenticesAnswer<'a> {
    apprentices: Vec<TutoringInFull<'a>>,
}

/// `GET /tutoring/apprentice-progress`: the member's own ongoing tutoring,
/// `null` when they have none.
pub async fn read_own(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::ReadingOwn).await?;
    let nothing = || Json(json!({ "progress": null })).into_response();
    let Some((staff_id, _)) = staff_line(db, &data_id, &member.session.user_id).await? else {
        return Ok(nothing());
    };
    let tutoring = period::Entity::find()
        .filter(period::Column::GuildId.eq(member.guild_id.as_str()))
        .filter(period::Column::StaffUserId.eq(staff_id.as_str()))
        .filter(period::Column::Status.eq(TestingPeriodStatus::Ongoing))
        .one(db)
        .await?;
    let Some(tutoring) = tutoring else {
        return Ok(nothing());
    };
    let shows = Shows {
        newcomer: false,
        every_report: true,
        logs: true,
        absences: 5,
        open_ended_absences: false,
    };
    let tutoring = [tutoring];
    let rows = read_rows(db, &data_id, &tutoring, &shows).await?;
    let progress = rows.in_full(&tutoring, &shows).pop();
    Ok(Json(ProgressAnswer { progress }).into_response())
}

/// `GET /tutoring/tutor-dashboard`: the ongoing tutorings the member
/// tutors, or all of them for an administrator.
pub async fn read_tutored(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let mut tutorings = period::Entity::find()
        .filter(period::Column::GuildId.eq(member.guild_id.as_str()))
        .filter(period::Column::Status.eq(TestingPeriodStatus::Ongoing));
    if !member.access.can_manage_settings() {
        let Some((staff_id, _)) = staff_line(db, &data_id, &member.session.user_id).await? else {
            return Ok(Json(json!({ "apprentices": [] })).into_response());
        };
        tutorings = tutorings.filter(period::Column::MentorId.eq(staff_id));
    }
    let tutorings = tutorings.all(db).await?;
    let shows = Shows {
        newcomer: true,
        every_report: false,
        logs: false,
        absences: 3,
        open_ended_absences: true,
    };
    let rows = read_rows(db, &data_id, &tutorings, &shows).await?;
    let apprentices = rows.in_full(&tutorings, &shows);
    Ok(Json(ApprenticesAnswer { apprentices }).into_response())
}

/// What the tutorings are shown with. A tutoring stays with its own server; the
/// staff, the objectives, the voice time and the absences are those of `data_id`,
/// the server whose data a network shares.
#[derive(Default)]
struct Rows {
    staff: HashMap<String, staff_member::Model>,
    objectives: Vec<objective::Model>,
    states: Vec<progress::Model>,
    reports: Vec<report::Model>,
    logs: Vec<log::Model>,
    /// By Discord account.
    voice: HashMap<String, VoiceTime>,
    absences: Vec<absence::Model>,
}

async fn read_rows(
    db: &ADb,
    data_id: &str,
    tutorings: &[period::Model],
    shows: &Shows,
) -> Result<Rows, DbErr> {
    if tutorings.is_empty() {
        return Ok(Rows::default());
    }
    let ids = || tutorings.iter().map(|tutoring| tutoring.id.as_str());
    let people = people_of(tutorings, &[]);
    let logs = async {
        if !shows.logs {
            return Ok(Vec::new());
        }
        log::Entity::find()
            .filter(log::Column::PeriodId.is_in(ids()))
            .order_by_desc(log::Column::CreatedAt)
            .all(db)
            .await
    };
    let (staff, objectives, states, reports, logs) = tokio::try_join!(
        staff_by_id(db, people.into_iter()),
        objective::Entity::find()
            .filter(objective::Column::GuildId.eq(data_id))
            .order_by_asc(objective::Column::SortOrder)
            .all(db),
        progress::Entity::find()
            .filter(progress::Column::PeriodId.is_in(ids()))
            .all(db),
        report::Entity::find()
            .filter(report::Column::PeriodId.is_in(ids()))
            .order_by_desc(report::Column::CreatedAt)
            .all(db),
        logs,
    )?;

    let newcomers = || {
        tutorings
            .iter()
            .filter_map(|tutoring| staff.get(&tutoring.staff_user_id))
    };
    let mut coming = Condition::any().add(absence::Column::EndDate.gte(Utc::now().naive_utc()));
    if shows.open_ended_absences {
        coming = coming.add(absence::Column::IsIndefinite.eq(true));
    }
    let (voice, absences) = tokio::try_join!(
        profile::Entity::find()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::VoiceTimeSeconds,
                profile::Column::VoiceSessionCount,
            ])
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(profile::Column::UserId.is_in(newcomers().map(|line| line.user_id.as_str())))
            .into_tuple::<(String, i32, i32)>()
            .all(db),
        absence::Entity::find()
            .filter(absence::Column::GuildId.eq(data_id))
            .filter(absence::Column::StaffUserId.is_in(newcomers().map(|line| line.id.as_str())))
            .filter(coming)
            .order_by_asc(absence::Column::StartDate)
            .all(db),
    )?;
    let voice = voice
        .into_iter()
        .map(|(user_id, voice_time_seconds, voice_session_count)| {
            let voice = VoiceTime {
                voice_time_seconds,
                voice_session_count,
            };
            (user_id, voice)
        })
        .collect();
    Ok(Rows {
        staff,
        objectives,
        states,
        reports,
        logs,
        voice,
        absences,
    })
}

/// The time a member spent in voice channels.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct VoiceTime {
    pub(super) voice_time_seconds: i32,
    pub(super) voice_session_count: i32,
}

/// A tutoring in full.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TutoringInFull<'a> {
    #[serde(flatten)]
    period: ShownPeriod<'a>,
    /// Left out for the newcomer, who knows who they are.
    #[serde(skip_serializing_if = "Option::is_none")]
    staff_member: Option<Option<StaffMember<'a>>>,
    mentor: Option<StaffMember<'a>>,
    checklist_progress: Vec<NotedObjective<'a>>,
    reports: Vec<ShownReport<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    logs: Option<Vec<ShownLog<'a>>>,
    full_checklist: Vec<AimedObjective<'a>>,
    vocal_stats: Option<VoiceTime>,
    absences: Vec<Absence<'a>>,
}

/// What was noted about an objective, and the objective.
#[derive(Serialize)]
struct NotedObjective<'a> {
    #[serde(flatten)]
    state: ShownState<'a>,
    item: Option<ShownObjective<'a>>,
}

/// An objective of the tutoring, and where the newcomer is with it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AimedObjective<'a> {
    item: ShownObjective<'a>,
    state: &'static str,
    completed_at: Option<IsoDate>,
    completed_by_user_id: Option<&'a str>,
}

impl Rows {
    /// Each of the `tutorings` with what `shows` asks for.
    fn in_full<'a>(
        &'a self,
        tutorings: &'a [period::Model],
        shows: &Shows,
    ) -> Vec<TutoringInFull<'a>> {
        let objective_by_id: HashMap<&str, &objective::Model> = self
            .objectives
            .iter()
            .map(|objective| (objective.id.as_str(), objective))
            .collect();
        let states = by_owner(&self.states, |state| &state.period_id);
        let reports = by_owner(&self.reports, |report| &report.period_id);
        let logs = by_owner(&self.logs, |log| &log.period_id);
        let absences = by_owner(&self.absences, |absence| &absence.staff_user_id);

        let shown = tutorings.iter().map(|tutoring| {
            let id = tutoring.id.as_str();
            let states = listed(&states, id);
            let newcomer = self.staff.get(&tutoring.staff_user_id);
            let mentor = tutoring.mentor_id.as_ref();
            let most_reports = if shows.every_report { usize::MAX } else { 1 };
            TutoringInFull {
                period: tutoring.into(),
                staff_member: shows.newcomer.then(|| newcomer.map(StaffMember::from)),
                mentor: mentor
                    .and_then(|id| self.staff.get(id))
                    .map(StaffMember::from),
                checklist_progress: states
                    .iter()
                    .map(|state| NotedObjective {
                        state: (*state).into(),
                        item: objective_by_id
                            .get(state.item_id.as_str())
                            .map(|objective| (*objective).into()),
                    })
                    .collect(),
                reports: listed(&reports, id)
                    .iter()
                    .take(most_reports)
                    .map(|report| (*report).into())
                    .collect(),
                logs: shows
                    .logs
                    .then(|| listed(&logs, id).iter().map(|log| (*log).into()).collect()),
                full_checklist: self.checklist(tutoring, states),
                vocal_stats: newcomer.and_then(|line| self.voice.get(&line.user_id).copied()),
                absences: listed(&absences, &tutoring.staff_user_id)
                    .iter()
                    .take(shows.absences)
                    .map(|absence| (*absence).into())
                    .collect(),
            }
        });
        shown.collect()
    }

    /// Every objective of `tutoring`, whether or not it was touched yet.
    fn checklist<'a>(
        &'a self,
        tutoring: &period::Model,
        states: &[&'a progress::Model],
    ) -> Vec<AimedObjective<'a>> {
        let states: HashMap<&str, &progress::Model> = states
            .iter()
            .map(|state| (state.item_id.as_str(), *state))
            .collect();
        self.objectives
            .iter()
            .filter(|objective| applies_to(objective, tutoring))
            .map(|objective| {
                let state = states.get(objective.id.as_str());
                AimedObjective {
                    item: objective.into(),
                    state: state.map_or(UNCHECKED, |state| state.state.db_value()),
                    completed_at: state.and_then(|state| state.completed_at.map(IsoDate)),
                    completed_by_user_id: state
                        .and_then(|state| state.completed_by_user_id.as_deref()),
                }
            })
            .collect()
    }
}

/// The rows of `owner`.
fn listed<'r, 'a, T>(owned: &'r HashMap<&str, Vec<&'a T>>, owner: &str) -> &'r [&'a T] {
    owned.get(owner).map_or(&[], Vec::as_slice)
}

/// Where a newcomer is with an objective.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownState<'a> {
    id: &'a str,
    #[serde(rename = "testingPeriodId")]
    period_id: &'a str,
    item_id: &'a str,
    state: &'static str,
    completed_at: Option<IsoDate>,
    completed_by_user_id: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a progress::Model> for ShownState<'a> {
    fn from(state: &'a progress::Model) -> Self {
        Self {
            id: &state.id,
            period_id: &state.period_id,
            item_id: &state.item_id,
            state: state.state.db_value(),
            completed_at: state.completed_at.map(IsoDate),
            completed_by_user_id: state.completed_by_user_id.as_deref(),
            created_at: IsoDate(state.created_at),
            updated_at: IsoDate(state.updated_at),
        }
    }
}

/// An entry of the logbook a newcomer keeps.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownLog<'a> {
    id: &'a str,
    #[serde(rename = "testingPeriodId")]
    period_id: &'a str,
    content: &'a str,
    date: IsoDate,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a log::Model> for ShownLog<'a> {
    fn from(log: &'a log::Model) -> Self {
        Self {
            id: &log.id,
            period_id: &log.period_id,
            content: &log.content,
            date: IsoDate(log.date),
            created_at: IsoDate(log.created_at),
            updated_at: IsoDate(log.updated_at),
        }
    }
}
