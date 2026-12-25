//! What the sheet holds.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};
use sea_orm::Condition;

use crate::{
    ongoing_in_full::shown_log,
    overview::{applies_to, summaries},
    settings,
    trial_periods::shown_report,
};
use base::common::writing::format::iso_date;
use entities_servers::member_profile as profile;
use entities_team::{
    doing_list as list, doing_list_column as step, doing_list_item as card,
    mentor_report as report, staff_absence as absence, staff_member, staff_task as task,
    testing_period as period, tutoring_checklist_progress as progress,
    tutoring_checklist_progress::TutoringItemState, tutoring_item as objective,
    tutoring_log as log,
};
use guild_core::staff_rows::staff_by_id;

/// What a sheet lists at most.
const MOST_LOGS: u64 = 100;

const MOST_ABSENCES: u64 = 5;

const MOST_MISSIONS: u64 = 100;

/// The whole sheet of a tutoring, read again: `None` once it is gone.
pub(super) async fn sheet(
    db: &ADb,
    data_id: &str,
    guild_id: &str,
    period_id: &str,
) -> Result<Option<Value>, DbErr> {
    let tutoring = period::Entity::find()
        .filter(period::Column::Id.eq(period_id))
        .filter(period::Column::GuildId.eq(guild_id))
        .one(db)
        .await?;
    let Some(tutoring) = tutoring else {
        return Ok(None);
    };
    let coming = Condition::any()
        .add(absence::Column::EndDate.gte(Utc::now().naive_utc()))
        .add(absence::Column::IsIndefinite.eq(true));
    let (settings, objectives, states, reports, logs, absences, newcomer) = tokio::try_join!(
        settings::of_server(db, data_id),
        objective::Entity::find()
            .filter(objective::Column::GuildId.eq(data_id))
            .order_by_asc(objective::Column::SortOrder)
            .order_by_asc(objective::Column::CreatedAt)
            .all(db),
        progress::Entity::find()
            .filter(progress::Column::PeriodId.eq(period_id))
            .all(db),
        report::Entity::find()
            .filter(report::Column::PeriodId.eq(period_id))
            .order_by_desc(report::Column::CreatedAt)
            .all(db),
        log::Entity::find()
            .filter(log::Column::PeriodId.eq(period_id))
            .order_by_desc(log::Column::Date)
            .limit(MOST_LOGS)
            .all(db),
        absence::Entity::find()
            .filter(absence::Column::GuildId.eq(data_id))
            .filter(absence::Column::StaffUserId.eq(tutoring.staff_user_id.as_str()))
            .filter(coming)
            .order_by_asc(absence::Column::StartDate)
            .limit(MOST_ABSENCES)
            .all(db),
        staff_member::Entity::find_by_id(tutoring.staff_user_id.as_str()).one(db),
    )?;
    let newcomer_user_id = newcomer.map(|newcomer| newcomer.user_id);

    let only_this = Condition::all().add(period::Column::Id.eq(period_id));
    let interval = settings.report_interval_days;
    let (summary, authors, voice, missions) = tokio::try_join!(
        summaries(db, guild_id, only_this, &objectives, interval),
        staff_by_id(db, reports.iter().map(|report| report.author_id.as_str())),
        voice_time(db, data_id, newcomer_user_id.as_deref()),
        missions(db, &tutoring, newcomer_user_id.as_deref()),
    )?;
    let Some(mut shown) = summary.into_iter().next() else {
        return Ok(None);
    };

    let state_of =
        |objective: &objective::Model| states.iter().find(|state| state.item_id == objective.id);
    let objectives: Vec<_> = objectives
        .iter()
        .filter(|objective| applies_to(objective, &tutoring))
        .map(|objective| {
            let state = state_of(objective);
            let unchecked = TutoringItemState::Unchecked;
            json!({
                "id": objective.id,
                "category": objective.category,
                "title": objective.title,
                "description": objective.description,
                "state": state.map_or(&unchecked, |state| &state.state).db_value(),
                "completedAt": state.and_then(|state| state.completed_at.as_ref().map(iso_date)),
            })
        })
        .collect();
    let reports: Vec<_> = reports
        .iter()
        .map(|report| {
            let mut shown = shown_report(report);
            shown["author"] = authors.get(&report.author_id).map(staff_card).into();
            shown
        })
        .collect();
    let absences: Vec<_> = absences
        .iter()
        .map(|absence| {
            json!({
                "id": absence.id,
                "startDate": iso_date(&absence.start_date),
                "endDate": absence.end_date.as_ref().map(iso_date),
                "isIndefinite": absence.is_indefinite,
                "reason": absence.reason,
                "status": absence.status.db_value(),
            })
        })
        .collect();

    let counted = |value: &Value| value.as_i64().unwrap_or(0);
    let days = counted(&shown["daysElapsed"]);
    let acquired = counted(&shown["progress"]["acquired"]);
    let total = counted(&shown["progress"]["total"]);
    let written = counted(&shown["reports"]);
    let least_days = i64::from(settings.min_test_days);
    // Only the duration holds the decision back: the two others inform it.
    shown["readiness"] = json!([
        { "key": "duration", "ok": days >= least_days, "blocking": true, "value": days, "target": least_days },
        { "key": "objectives", "ok": total == 0 || acquired == total, "blocking": false, "value": acquired, "target": total },
        { "key": "reports", "ok": written > 0, "blocking": false, "value": written, "target": 1 },
    ]);
    shown["objectives"] = objectives.into();
    shown["reports"] = reports.into();
    shown["logs"] = logs.iter().map(shown_log).collect::<Vec<Value>>().into();
    shown["absences"] = absences.into();
    shown["vocalStats"] = voice;
    shown["missions"] = missions;
    shown["config"] = json!({
        "minTestDays": settings.min_test_days,
        "reportIntervalDays": settings.report_interval_days,
    });
    Ok(Some(shown))
}

/// What a sheet shows of the author of a report.
fn staff_card(member: &staff_member::Model) -> Value {
    json!({
        "id": member.id,
        "userId": member.user_id,
        "username": member.username,
        "displayName": member.display_name,
        "avatarUrl": member.avatar_url,
        "grade": member.grade,
    })
}

/// The time the newcomer spent in voice channels, `null` without a profile.
async fn voice_time(db: &ADb, data_id: &str, user_id: Option<&str>) -> Result<Value, DbErr> {
    let Some(user_id) = user_id else {
        return Ok(Value::Null);
    };
    let voice = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::VoiceTimeSeconds,
            profile::Column::VoiceSessionCount,
        ])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.eq(user_id))
        .into_tuple::<(i32, i32)>()
        .one(db)
        .await?;
    Ok(voice.map_or(
        Value::Null,
        |(seconds, sessions)| json!({ "voiceTimeSeconds": seconds, "voiceSessionCount": sessions }),
    ))
}

/// The list the missions of the tutoring are followed on and its first
/// cards, `null` when the tutoring has none.
async fn missions(
    db: &ADb,
    tutoring: &period::Model,
    newcomer_user_id: Option<&str>,
) -> Result<Value, DbErr> {
    let Some(list_id) = tutoring.doing_list_id.as_deref() else {
        return Ok(Value::Null);
    };
    let Some(list) = list::Entity::find_by_id(list_id).one(db).await? else {
        return Ok(Value::Null);
    };
    let (cards, steps) = tokio::try_join!(
        card::Entity::find()
            .filter(card::Column::ListId.eq(list_id))
            .order_by_asc(card::Column::Number)
            .limit(MOST_MISSIONS)
            .all(db),
        step::Entity::find()
            .filter(step::Column::ListId.eq(list_id))
            .all(db),
    )?;
    let task_ids = cards
        .iter()
        .filter_map(|card| card.staff_task_id.as_deref());
    let tasks = task::Entity::find()
        .select_only()
        .columns([task::Column::Id, task::Column::AssigneeId])
        .filter(task::Column::Id.is_in(task_ids))
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
    let assignees = staff_by_id(db, tasks.iter().map(|(_, assignee)| assignee.as_str())).await?;
    // The Discord id of whoever a card is given to.
    let given_to = |card: &card::Model| {
        let task_id = card.staff_task_id.as_ref()?;
        let (_, assignee) = tasks.iter().find(|(id, _)| id == task_id)?;
        assignees.get(assignee).map(|line| line.user_id.as_str())
    };

    let items: Vec<Value> = cards
        .iter()
        .filter_map(|card| {
            let step = steps.iter().find(|step| step.id == card.column_id)?;
            let given_to = given_to(card);
            Some(json!({
                "id": card.id,
                "key": format!("{}-{}", list.key, card.number),
                "title": card.title,
                "dueDate": card.due_date.as_ref().map(iso_date),
                "column": step.name,
                "done": step.is_done,
                "assignedToApprentice": given_to.is_some() && given_to == newcomer_user_id,
            }))
        })
        .collect();
    Ok(json!({
        "list": { "id": list.id, "name": list.name, "key": list.key },
        "items": items,
    }))
}
