//! `GET /tutoring/overview`: what a member sees on opening the page. Their
//! own tutoring, those they tutor and, for those in charge, all of them.
use chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::{Doing, enter, is_in_charge, settings, staff_line};
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_team::{
    mentor_report as report, staff_member, testing_period as period,
    testing_period::TestingPeriodStatus, tutoring_checklist_progress as progress,
    tutoring_checklist_progress::TutoringItemState, tutoring_item as objective,
};
use guild_core::access::InGuild;

/// The tutorings a list shows at most.
const MOST_TUTORINGS: u64 = 200;
const SECONDS_IN_DAY: i64 = 86_400;

/// What a tutoring shows of its newcomer and of its tutor.
type StaffCard = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
);

fn staff_card(card: &StaffCard) -> Value {
    let (id, user_id, username, display_name, avatar_url, grade) = card;
    json!({
        "id": id,
        "userId": user_id,
        "username": username,
        "displayName": display_name,
        "avatarUrl": avatar_url,
        "grade": grade,
    })
}

/// An objective counts for a tutoring when it is for everyone, or aims at
/// its pole and its grade.
pub(super) fn applies_to(objective: &objective::Model, tutoring: &period::Model) -> bool {
    let same = |wanted: &Option<String>, aimed: &Option<String>| {
        wanted.as_deref().is_none_or(str::is_empty) || wanted == aimed
    };
    same(&objective.hierarchy_id, &tutoring.hierarchy_id)
        && same(&objective.grade, &tutoring.target_grade)
}

/// The tutorings of the server matching `which`, the latest first, each
/// summed up: how far the objectives are, and when the tutor reports next.
pub(super) async fn summaries(
    db: &ADb,
    guild_id: &str,
    which: Condition,
    objectives: &[objective::Model],
    report_interval_days: i32,
) -> Result<Vec<Value>, DbErr> {
    let tutorings = period::Entity::find()
        .filter(period::Column::GuildId.eq(guild_id))
        .filter(which)
        .order_by_desc(period::Column::StartDate)
        .limit(MOST_TUTORINGS)
        .all(db)
        .await?;
    if tutorings.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<&str> = tutorings
        .iter()
        .map(|tutoring| tutoring.id.as_str())
        .collect();

    let states = progress::Entity::find()
        .select_only()
        .columns([
            progress::Column::PeriodId,
            progress::Column::ItemId,
            progress::Column::State,
        ])
        .filter(progress::Column::PeriodId.is_in(ids.iter().copied()))
        .into_tuple::<(String, String, TutoringItemState)>()
        .all(db);
    let reports = report::Entity::find()
        .select_only()
        .column(report::Column::PeriodId)
        .column_as(report::Column::Id.count(), "reports")
        .filter(report::Column::PeriodId.is_in(ids.iter().copied()))
        .group_by(report::Column::PeriodId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let staff_ids: HashSet<&str> = tutorings
        .iter()
        .flat_map(|tutoring| {
            [
                Some(tutoring.staff_user_id.as_str()),
                tutoring.mentor_id.as_deref(),
            ]
        })
        .flatten()
        .collect();
    let staff = staff_member::Entity::find()
        .select_only()
        .columns([
            staff_member::Column::Id,
            staff_member::Column::UserId,
            staff_member::Column::Username,
            staff_member::Column::DisplayName,
            staff_member::Column::AvatarUrl,
            staff_member::Column::Grade,
        ])
        .filter(staff_member::Column::Id.is_in(staff_ids))
        .into_tuple::<StaffCard>()
        .all(db);
    let (states, reports, staff) = tokio::try_join!(states, reports, staff)?;

    let states: HashMap<(&str, &str), &TutoringItemState> = states
        .iter()
        .map(|(tutoring, objective, state)| ((tutoring.as_str(), objective.as_str()), state))
        .collect();
    let reports: HashMap<String, i64> = reports.into_iter().collect();
    let staff: HashMap<&str, Value> = staff
        .iter()
        .map(|card| (card.0.as_str(), staff_card(card)))
        .collect();
    let now = Utc::now().naive_utc();

    Ok(tutorings
        .iter()
        .map(|tutoring| {
            let applicable: Vec<&objective::Model> = objectives
                .iter()
                .filter(|objective| applies_to(objective, tutoring))
                .collect();
            let reached = |state: TutoringItemState| {
                applicable
                    .iter()
                    .filter(|objective| {
                        states.get(&(tutoring.id.as_str(), objective.id.as_str())) == Some(&&state)
                    })
                    .count()
            };
            let is_ongoing = tutoring.status == TestingPeriodStatus::Ongoing;
            let next_report = (is_ongoing && tutoring.mentor_id.is_some()).then(|| {
                tutoring.last_report_at.unwrap_or(tutoring.start_date)
                    + TimeDelta::days(i64::from(report_interval_days))
            });
            let lasted = tutoring.end_date.unwrap_or(now) - tutoring.start_date;
            json!({
                "id": tutoring.id,
                "status": tutoring.status.db_value(),
                "startDate": iso_date(&tutoring.start_date),
                "endDate": tutoring.end_date.as_ref().map(iso_date),
                "plannedDurationDays": tutoring.planned_duration_days,
                "targetGrade": tutoring.target_grade,
                "hierarchyId": tutoring.hierarchy_id,
                "notes": tutoring.notes,
                "doingListId": tutoring.doing_list_id,
                "apprentice": staff.get(tutoring.staff_user_id.as_str()),
                "mentor": tutoring.mentor_id.as_deref().and_then(|mentor| staff.get(mentor)),
                "daysElapsed": lasted.num_seconds().div_euclid(SECONDS_IN_DAY).max(0),
                "progress": {
                    "total": applicable.len(),
                    "acquired": reached(TutoringItemState::Acquired),
                    "learning": reached(TutoringItemState::Known),
                },
                "reports": reports.get(&tutoring.id).copied().unwrap_or(0),
                "lastReportAt": tutoring.last_report_at.as_ref().map(iso_date),
                "nextReportAt": next_report.as_ref().map(iso_date),
                "reportOverdue": next_report.is_some_and(|due| due < now),
            })
        })
        .collect())
}

/// `GET /tutoring/overview`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::ReadingOwn).await?;
    let (line, settings, objectives) = tokio::try_join!(
        staff_line(db, &data_id, &member.session.user_id),
        settings::of_server(db, &data_id),
        objective::Entity::find()
            .filter(objective::Column::GuildId.eq(data_id.as_str()))
            .all(db),
    )?;
    let is_tutor = line.as_ref().is_some_and(|(_, is_tutor)| *is_tutor);
    let can_manage = is_in_charge(&member, is_tutor);
    let interval = settings.report_interval_days;
    let ongoing = || Condition::all().add(period::Column::Status.eq(TestingPeriodStatus::Ongoing));

    let (mine, mentoring) = match &line {
        Some((staff_id, _)) => {
            let mine = ongoing().add(period::Column::StaffUserId.eq(staff_id.as_str()));
            let mentoring = ongoing().add(period::Column::MentorId.eq(staff_id.as_str()));
            tokio::try_join!(
                summaries(db, &member.guild_id, mine, &objectives, interval),
                summaries(db, &member.guild_id, mentoring, &objectives, interval),
            )?
        }
        None => (Vec::new(), Vec::new()),
    };
    let all = if can_manage {
        summaries(
            db,
            &member.guild_id,
            Condition::all(),
            &objectives,
            interval,
        )
        .await?
    } else {
        Vec::new()
    };

    Ok(Json(json!({
        "canManage": can_manage,
        "isTutor": is_tutor,
        "mine": mine.first(),
        "mentoring": mentoring,
        "all": all,
        "config": {
            "minTestDays": settings.min_test_days,
            "reportIntervalDays": settings.report_interval_days,
        },
    }))
    .into_response())
}
