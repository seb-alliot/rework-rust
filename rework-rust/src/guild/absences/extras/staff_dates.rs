//! What the staff follows: tasks, tutorings, sanctions, absences, reminders.
use chrono::TimeDelta;
use runique::prelude::*;
use sea_orm::{Condition, DerivePartialModel};

use super::{Item, Items, LONGEST_TITLE, MOST_RUNS_A_DAY, Meta, Period, name_of, said};
use crate::named_staff::named_staff;
use base_scheduling::cron;
use base_writing::{
    format::{IsoDate, iso_date},
    sent_values::cut_text,
};
use entities_automations::scheduled_task as task;
use entities_sanctions::sanction::{self, SanctionStatus, SanctionType};
use entities_team::{
    staff_absence as absence, staff_absence::AbsenceStatus, staff_reminder as reminder,
    testing_period as tutoring, testing_period::TestingPeriodStatus,
};

const MOST_SANCTIONS: u64 = 200;

pub(super) const CANCELLED: &str = "CANCELLED";

/// The member's own reminders, without those about a meeting, a call or a
/// task: the planning shows them there.
pub(super) async fn reminders(period: Period<'_>, user_id: &str) -> Items {
    let reminders = reminder::Entity::find()
        .filter(reminder::Column::GuildId.eq(period.data_id))
        .filter(reminder::Column::UserId.eq(user_id))
        .filter(reminder::Column::TaskId.is_null())
        .filter(reminder::Column::CallId.is_null())
        .filter(reminder::Column::MeetingId.is_null())
        .filter(reminder::Column::TargetTime.between(period.start, period.end))
        .all(period.db)
        .await?;
    let shown = reminders.into_iter().map(|reminder| {
        let first_line = reminder.message.split('\n').next().unwrap_or_default();
        Item {
            kind: "reminder",
            id: reminder.id,
            title: cut_text(first_line, LONGEST_TITLE).to_string(),
            start: Some(IsoDate(reminder.target_time)),
            end: None,
            description: Some(reminder.message),
            external_url: None,
            href: "/planning".into(),
            meta: Meta::Reminder {
                fired: reminder.fired,
                repeat: reminder.repeat,
            },
        }
    });
    Ok(shown.collect())
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "task::Entity")]
struct PlannedTask {
    id: String,
    name: String,
    kind: String,
    cron: String,
    target_id: Option<String>,
    message: Option<String>,
    run_once: bool,
}

/// The runs of the planned tasks, the server's own even inside a network.
pub(super) async fn tasks(period: Period<'_>) -> Items {
    let tasks = task::Entity::find()
        .filter(task::Column::GuildId.eq(period.guild_id))
        .filter(task::Column::Enabled.eq(true))
        .into_partial_model::<PlannedTask>()
        .all(period.db)
        .await?;
    let days = (period.end - period.start).num_milliseconds() as f64 / 86_400_000.0;
    let most = (days.max(1.0) * MOST_RUNS_A_DAY).ceil() as usize;
    let mut items = Vec::new();
    for task in &tasks {
        let mut runs = cron::occurrences(&task.cron, period.start, period.end, most + 1);
        if runs.len() > most {
            continue;
        }
        if task.run_once {
            runs.truncate(1);
        }
        items.extend(runs.into_iter().map(|run| Item {
            kind: "schedule",
            id: format!("{}:{}", task.id, iso_date(&run)),
            title: task.name.clone(),
            start: Some(IsoDate(run)),
            end: None,
            description: task.message.clone(),
            external_url: None,
            href: "/schedules".into(),
            meta: Meta::Schedule {
                task_type: task.kind.clone(),
                channel_id: task.target_id.clone(),
                run_once: task.run_once,
            },
        }));
    }
    Ok(items)
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "tutoring::Entity")]
struct EndingTutoring {
    id: String,
    staff_user_id: String,
    mentor_id: Option<String>,
    start_date: NaiveDateTime,
    end_date: Option<NaiveDateTime>,
    planned_duration_days: i32,
    target_grade: Option<String>,
}

/// The ends of the tutorings going on: the date set, else the days planned
/// from the start. A tutoring is the server's own, even inside a network.
pub(super) async fn tutorings(period: Period<'_>) -> Items {
    let mut ending: Vec<(NaiveDateTime, EndingTutoring)> = tutoring::Entity::find()
        .filter(tutoring::Column::GuildId.eq(period.guild_id))
        .filter(tutoring::Column::Status.eq(TestingPeriodStatus::Ongoing))
        .into_partial_model::<EndingTutoring>()
        .all(period.db)
        .await?
        .into_iter()
        .map(|tutoring| {
            let planned = TimeDelta::days(i64::from(tutoring.planned_duration_days));
            let end = tutoring.end_date.unwrap_or(tutoring.start_date + planned);
            (end, tutoring)
        })
        .collect();
    ending.retain(|(end, _)| period.holds(*end, None));
    let ids: HashSet<&str> = ending
        .iter()
        .flat_map(|(_, tutoring)| {
            let tutored = Some(tutoring.staff_user_id.as_str());
            tutored.into_iter().chain(tutoring.mentor_id.as_deref())
        })
        .collect();
    let staff = named_staff(period.db, ids).await?;
    let shown = ending.into_iter().filter_map(|(end, tutoring)| {
        let tutored = staff.get(tutoring.staff_user_id.as_str())?;
        let tutor = tutoring.mentor_id.as_deref().and_then(|id| staff.get(id));
        Some(Item {
            kind: "testing_end",
            id: tutoring.id,
            title: name_of(tutored).unwrap_or(&tutored.user_id).to_string(),
            start: Some(IsoDate(end)),
            end: None,
            description: None,
            external_url: None,
            href: "/tutoring".into(),
            meta: Meta::TestingEnd {
                mentor: tutor.and_then(name_of).map(String::from),
                target_grade: tutoring.target_grade,
            },
        })
    });
    Ok(shown.collect())
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "sanction::Entity")]
struct EndingSanction {
    id: String,
    kind: SanctionType,
    target_user_id: String,
    target_tag: Option<String>,
    reason: String,
    expires_at: Option<NaiveDateTime>,
}

pub(super) async fn sanctions(period: Period<'_>) -> Items {
    let sanctions = sanction::Entity::find()
        .filter(sanction::Column::GuildId.eq(period.data_id))
        .filter(sanction::Column::Status.eq(SanctionStatus::Active))
        .filter(sanction::Column::Kind.is_in([SanctionType::Timeout, SanctionType::TempBan]))
        .filter(sanction::Column::ExpiresAt.between(period.start, period.end))
        .limit(MOST_SANCTIONS)
        .into_partial_model::<EndingSanction>()
        .all(period.db)
        .await?;
    let shown = sanctions.into_iter().map(|sanction| Item {
        kind: "sanction_end",
        id: sanction.id,
        title: sanction
            .target_tag
            .and_then(said)
            .unwrap_or(sanction.target_user_id),
        start: sanction.expires_at.map(IsoDate),
        end: None,
        description: Some(sanction.reason),
        external_url: None,
        href: "/security/sanctions".into(),
        meta: Meta::SanctionEnd {
            sanction_type: sanction.kind.db_value(),
        },
    });
    Ok(shown.collect())
}

type AbsenceRow = (String, NaiveDateTime, Option<NaiveDateTime>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TeamAbsence {
    staff_name: String,
    start: IsoDate,
    end: Option<IsoDate>,
}

/// The absences of the whole team: the calendar only has the members ticked,
/// and the page warns when too few are left.
pub(super) async fn absences(period: Period<'_>) -> Result<Vec<TeamAbsence>, DbErr> {
    let absences: Vec<AbsenceRow> = absence::Entity::find()
        .select_only()
        .columns([
            absence::Column::StaffUserId,
            absence::Column::StartDate,
            absence::Column::EndDate,
        ])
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
        .into_tuple()
        .all(period.db)
        .await?;
    // Collected first: a closure that lends a name, kept inside a future,
    // stops the handler from being `Send`.
    let ids: HashSet<&str> = absences.iter().map(|(away, ..)| away.as_str()).collect();
    let staff = named_staff(period.db, ids).await?;
    let shown = absences.iter().filter_map(|(away, start, end)| {
        let away = staff.get(away)?;
        Some(TeamAbsence {
            staff_name: name_of(away).unwrap_or(&away.user_id).to_string(),
            start: IsoDate(*start),
            end: end.map(IsoDate),
        })
    });
    Ok(shown.collect())
}
