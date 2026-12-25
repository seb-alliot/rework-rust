//! `GET /tutoring/apprentice-progress` and `GET /tutoring/tutor-dashboard`:
//! the ongoing tutorings in full, with every objective, the reports, the
//! voice time of the newcomer and their coming absences.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::{
    Doing, enter, objectives,
    overview::applies_to,
    staff_line,
    trial_periods::{shown_period, shown_report},
};
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_servers::member_profile as profile;
use entities_team::{
    mentor_report as report, staff_absence as absence, testing_period as period,
    testing_period::TestingPeriodStatus, tutoring_checklist_progress as progress,
    tutoring_item as objective, tutoring_log as log,
};
use guild_core::{access::InGuild, staff_rows as rows, staff_rows::staff_by_id};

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
    let progress = in_full(db, &data_id, &[tutoring], &shows).await?.pop();
    Ok(Json(json!({ "progress": progress })).into_response())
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
    let apprentices = in_full(db, &data_id, &tutorings, &shows).await?;
    Ok(Json(json!({ "apprentices": apprentices })).into_response())
}

/// Each tutoring with what `shows` asks for. A tutoring stays with its own
/// server; the staff, the objectives, the voice time and the absences are
/// those of `data_id`, the server whose data a network shares.
async fn in_full(
    db: &ADb,
    data_id: &str,
    tutorings: &[period::Model],
    shows: &Shows,
) -> Result<Vec<Value>, DbErr> {
    if tutorings.is_empty() {
        return Ok(Vec::new());
    }
    let ids = || tutorings.iter().map(|tutoring| tutoring.id.as_str());
    // Gathered before the queries: a closure kept across an `.await` is not
    // general enough for the handler.
    let people: Vec<&str> = tutorings
        .iter()
        .flat_map(|tutoring| {
            [
                Some(tutoring.staff_user_id.as_str()),
                tutoring.mentor_id.as_deref(),
            ]
        })
        .flatten()
        .collect();
    let (staff, objectives, states, reports) = tokio::try_join!(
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
    )?;
    let logs = if shows.logs {
        log::Entity::find()
            .filter(log::Column::PeriodId.is_in(ids()))
            .order_by_desc(log::Column::CreatedAt)
            .all(db)
            .await?
    } else {
        Vec::new()
    };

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
    let voice: HashMap<&str, (i32, i32)> = voice
        .iter()
        .map(|(user_id, seconds, sessions)| (user_id.as_str(), (*seconds, *sessions)))
        .collect();
    let objective_by_id: HashMap<&str, &objective::Model> = objectives
        .iter()
        .map(|objective| (objective.id.as_str(), objective))
        .collect();

    Ok(tutorings
        .iter()
        .map(|tutoring| {
            let own_states: HashMap<&str, &progress::Model> = states
                .iter()
                .filter(|state| state.period_id == tutoring.id)
                .map(|state| (state.item_id.as_str(), state))
                .collect();
            let checklist_progress: Vec<_> = states
                .iter()
                .filter(|state| state.period_id == tutoring.id)
                .map(|state| {
                    let mut shown = shown_state(state);
                    shown["item"] = objective_by_id
                        .get(state.item_id.as_str())
                        .map(|objective| objectives::objective_as_json(objective))
                        .into();
                    shown
                })
                .collect();
            let full_checklist: Vec<_> = objectives
                .iter()
                .filter(|objective| applies_to(objective, tutoring))
                .map(|objective| {
                    let state = own_states.get(objective.id.as_str());
                    json!({
                        "item": objectives::objective_as_json(objective),
                        "state": state.map_or(UNCHECKED.into(), |state| json!(state.state.db_value())),
                        "completedAt": state.and_then(|state| state.completed_at.as_ref().map(iso_date)),
                        "completedByUserId": state.and_then(|state| state.completed_by_user_id.as_deref()),
                    })
                })
                .collect();
            let reports: Vec<_> = reports
                .iter()
                .filter(|report| report.period_id == tutoring.id)
                .take(if shows.every_report { usize::MAX } else { 1 })
                .map(shown_report)
                .collect();
            let newcomer = staff.get(&tutoring.staff_user_id);
            let voice = newcomer
                .and_then(|line| voice.get(line.user_id.as_str()))
                .map(|(seconds, sessions)| {
                    json!({ "voiceTimeSeconds": seconds, "voiceSessionCount": sessions })
                });
            let absences: Vec<_> = absences
                .iter()
                .filter(|absence| absence.staff_user_id == tutoring.staff_user_id)
                .take(shows.absences)
                .map(rows::absence)
                .collect();
            let mentor = tutoring.mentor_id.as_ref().and_then(|id| staff.get(id));

            let mut shown = shown_period(tutoring);
            if shows.newcomer {
                shown["staffMember"] = newcomer.map(rows::staff_member).into();
            }
            shown["mentor"] = mentor.map(rows::staff_member).into();
            shown["checklistProgress"] = checklist_progress.into();
            shown["reports"] = reports.into();
            if shows.logs {
                shown["logs"] = logs
                    .iter()
                    .filter(|log| log.period_id == tutoring.id)
                    .map(shown_log)
                    .collect::<Vec<Value>>()
                    .into();
            }
            shown["fullChecklist"] = full_checklist.into();
            shown["vocalStats"] = voice.into();
            shown["absences"] = absences.into();
            shown
        })
        .collect())
}

fn shown_state(state: &progress::Model) -> Value {
    json!({
        "id": state.id,
        "testingPeriodId": state.period_id,
        "itemId": state.item_id,
        "state": state.state.db_value(),
        "completedAt": state.completed_at.as_ref().map(iso_date),
        "completedByUserId": state.completed_by_user_id,
        "createdAt": iso_date(&state.created_at),
        "updatedAt": iso_date(&state.updated_at),
    })
}

pub(super) fn shown_log(log: &log::Model) -> Value {
    json!({
        "id": log.id,
        "testingPeriodId": log.period_id,
        "content": log.content,
        "date": iso_date(&log.date),
        "createdAt": iso_date(&log.created_at),
        "updatedAt": iso_date(&log.updated_at),
    })
}
