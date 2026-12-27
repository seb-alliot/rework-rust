//! What the staff follows: tasks, tutorings, sanctions, absences, reminders.
use chrono::TimeDelta;
use runique::prelude::{serde_json::json, *};
use sea_orm::Condition;

use super::{Items, LONGEST_TITLE, MOST_RUNS_A_DAY, Period, name_of, non_empty_text};
use crate::staff_by_id;
use base_scheduling::cron;
use base_writing::{format::iso_date, sent_values::cut_text};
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
    let shown = reminders.iter().map(|reminder| {
        let first_line = reminder.message.split('\n').next().unwrap_or_default();
        json!({
            "kind": "reminder",
            "id": reminder.id,
            "title": cut_text(first_line, LONGEST_TITLE),
            "start": iso_date(&reminder.target_time),
            "description": reminder.message,
            "href": "/planning",
            "meta": { "fired": reminder.fired, "repeat": reminder.repeat },
        })
    });
    Ok(shown.collect())
}

/// The runs of the planned tasks, the server's own even inside a network.
pub(super) async fn tasks(period: Period<'_>) -> Items {
    let tasks = task::Entity::find()
        .filter(task::Column::GuildId.eq(period.guild_id))
        .filter(task::Column::Enabled.eq(true))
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
        items.extend(runs.iter().map(iso_date).map(|run| {
            json!({
                "kind": "schedule",
                "id": format!("{}:{run}", task.id),
                "title": task.name,
                "start": run,
                "description": task.message,
                "href": "/schedules",
                "meta": {
                    "taskType": task.kind,
                    "channelId": task.target_id,
                    "runOnce": task.run_once,
                },
            })
        }));
    }
    Ok(items)
}

/// The ends of the tutorings going on: the date set, else the days planned
/// from the start. A tutoring is the server's own, even inside a network.
pub(super) async fn tutorings(period: Period<'_>) -> Items {
    let mut ending: Vec<(NaiveDateTime, tutoring::Model)> = tutoring::Entity::find()
        .filter(tutoring::Column::GuildId.eq(period.guild_id))
        .filter(tutoring::Column::Status.eq(TestingPeriodStatus::Ongoing))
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
    let ids: Vec<&str> = ending
        .iter()
        .flat_map(|(_, tutoring)| {
            let tutored = Some(tutoring.staff_user_id.as_str());
            tutored.into_iter().chain(tutoring.mentor_id.as_deref())
        })
        .collect();
    let staff = staff_by_id(period.db, ids.into_iter()).await?;
    let shown = ending.iter().filter_map(|(end, tutoring)| {
        let tutored = staff.get(tutoring.staff_user_id.as_str())?;
        let tutor = tutoring.mentor_id.as_deref().and_then(|id| staff.get(id));
        Some(json!({
            "kind": "testing_end",
            "id": tutoring.id,
            "title": name_of(tutored).unwrap_or(&tutored.user_id),
            "start": iso_date(end),
            "href": "/tutoring",
            "meta": {
                "mentor": tutor.and_then(name_of),
                "targetGrade": tutoring.target_grade,
            },
        }))
    });
    Ok(shown.collect())
}

pub(super) async fn sanctions(period: Period<'_>) -> Items {
    let sanctions = sanction::Entity::find()
        .filter(sanction::Column::GuildId.eq(period.data_id))
        .filter(sanction::Column::Status.eq(SanctionStatus::Active))
        .filter(sanction::Column::Kind.is_in([SanctionType::Timeout, SanctionType::TempBan]))
        .filter(sanction::Column::ExpiresAt.between(period.start, period.end))
        .limit(MOST_SANCTIONS)
        .all(period.db)
        .await?;
    let shown = sanctions.iter().map(|sanction| {
        let tag = sanction.target_tag.as_deref().and_then(non_empty_text);
        json!({
            "kind": "sanction_end",
            "id": sanction.id,
            "title": tag.unwrap_or(&sanction.target_user_id),
            "start": sanction.expires_at.as_ref().map(iso_date),
            "description": sanction.reason,
            "href": "/security/sanctions",
            "meta": { "sanctionType": sanction.kind.db_value() },
        })
    });
    Ok(shown.collect())
}

/// The absences of the whole team: the calendar only has the members ticked,
/// and the page warns when too few are left.
pub(super) async fn absences(period: Period<'_>) -> Items {
    let absences = absence::Entity::find()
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
        .all(period.db)
        .await?;
    // Collected first: a closure that lends a name, kept inside a future,
    // stops the handler from being `Send`.
    let ids: Vec<&str> = absences
        .iter()
        .map(|absence| absence.staff_user_id.as_str())
        .collect();
    let staff = staff_by_id(period.db, ids.into_iter()).await?;
    let shown = absences.iter().filter_map(|absence| {
        let away = staff.get(absence.staff_user_id.as_str())?;
        Some(json!({
            "staffName": name_of(away).unwrap_or(&away.user_id),
            "start": iso_date(&absence.start_date),
            "end": absence.end_date.as_ref().map(iso_date),
        }))
    });
    Ok(shown.collect())
}
