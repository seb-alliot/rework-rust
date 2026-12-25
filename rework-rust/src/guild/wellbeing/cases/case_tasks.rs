//! `/wellbeing/cases/{case_id}/tasks` and `/plan`: what the cell plans to do
//! about a case.
use chrono::TimeDelta;
use runique::prelude::serde_json::json;
use runique::{http::request::Request as Page, prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use super::case_record::{Done, add_events, complete_case, context, locked, mark_case_active};
use crate::{Cell, formulaires::CaseTask, refused, sealed, setup::customization::Customization};
use base::common::{
    database::db::now,
    web::{
        request::JsonBody,
        response::Failure,
        sent_values::{cut_text, text},
    },
    writing::format::is_discord_id,
};
use entities_support::{
    wellbeing_case::Model as Case,
    wellbeing_case_task::{ActiveModel, Column, Entity},
};
use form_shared::sent_columns::checked;
use guild_core::access::{InGuild, Own};

const MOST_TASKS: u64 = 30;

#[derive(Deserialize)]
pub struct CaseInPath {
    case_id: String,
}

#[derive(Deserialize)]
pub struct TaskInPath {
    case_id: String,
    task_id: String,
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

fn too_many() -> Failure {
    let why = tf("api.wellbeing_tasks_full", &[&MOST_TASKS.to_string()]);
    Failure::refused(StatusCode::BAD_REQUEST, &why)
}

/// How many tasks the case may still take.
async fn room(transaction: &DatabaseTransaction, case_id: &str) -> Result<u64, DbErr> {
    let count = Entity::find()
        .filter(Column::CaseId.eq(case_id))
        .count(transaction)
        .await?;
    Ok(MOST_TASKS.saturating_sub(count))
}

/// `POST /wellbeing/cases/{case_id}/tasks`: `{ label, assigneeId?, dueAt? }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let label = CaseTask::label_in(text(sent.get("label")));
    let assignee = cut_text(text(sent.get("assigneeId")), 20);
    // Discord is asked before the case is locked.
    let is_follower =
        assignee.is_empty() || is_discord_id(assignee) && cell.has_in_team(assignee).await?;
    let due_at = CaseTask::due_in(text(sent.get("dueAt")));

    let transaction = db.begin().await?;
    let case = with_room(&transaction, &cell, &case_id).await?;
    if label.is_empty() {
        return Err(bad_request(CaseTask::NEEDS_LABEL));
    }
    if !is_follower {
        return Err(bad_request("api.wellbeing_task_assignee_not_in_cell"));
    }
    if !assignee.is_empty() && case.subject_user_id.as_deref() == Some(assignee) {
        return Err(bad_request("api.wellbeing_task_assignee_is_subject"));
    }
    let task = ActiveModel {
        label: Set(sealed(label, &context(&case_id))?),
        assignee_id: Set((!assignee.is_empty()).then(|| assignee.to_owned())),
        due_at: Set(due_at),
        ..Default::default()
    };
    plan(db, transaction, &cell, case_id, task).await
}

/// The same from the form of the page, which gives the task to nobody.
pub async fn add_sent(
    engine: &AEngine,
    member: &InGuild,
    case_id: String,
    sent: CaseTask,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member.clone()).await?;

    let transaction = db.begin().await?;
    with_room(&transaction, &cell, &case_id).await?;
    let form = checked(sent, request).await?;
    let task = ActiveModel {
        label: Set(sealed(form.label(), &context(&case_id))?),
        assignee_id: Set(None),
        due_at: Set(form.due_at()),
        ..Default::default()
    };
    plan(db, transaction, &cell, case_id, task).await
}

/// The case, locked, when it may take one more task.
async fn with_room(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    case_id: &str,
) -> Result<Case, Failure> {
    let case = locked(transaction, cell, case_id).await?;
    if room(transaction, case_id).await? == 0 {
        return Err(too_many());
    }
    Ok(case)
}

/// Saves `task`, whose label is sealed, in the case.
async fn plan(
    db: &ADb,
    transaction: DatabaseTransaction,
    cell: &Cell,
    case_id: String,
    task: ActiveModel,
) -> Result<Response, Failure> {
    let task = ActiveModel {
        case_id: Set(case_id.clone()),
        created_by_id: Set(cell.user_id().to_owned()),
        created_by_name: Set(cell.user_name().to_owned()),
        ..task
    };
    task.insert(&transaction).await?;
    mark_case_active(&transaction, &case_id).await?;
    add_events(&transaction, cell, &case_id, &[("TASK_ADDED", None)]).await?;
    transaction.commit().await?;

    let item = complete_case(db, &case_id).await?;
    Ok((StatusCode::CREATED, Json(json!({ "item": item }))).into_response())
}

/// `POST /wellbeing/cases/{case_id}/plan`: `{ planId }`. The tasks of one of
/// the cell's plans, as many as the case may still take.
pub async fn apply_plan(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    locked(&transaction, &cell, &case_id).await?;
    let plan = cut_text(text(sent.get("planId")), 32);
    let steps = Customization::of(cell.config.as_ref())
        .plan(plan)
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.wellbeing_plan_not_found"))?;
    let room = room(&transaction, &case_id).await?;
    let (at, sealed_with) = (now(), context(&case_id));
    let mut tasks = Vec::new();
    for (label, due_days) in steps.into_iter().take(room as usize) {
        tasks.push(ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            case_id: Set(case_id.clone()),
            label: Set(sealed(&label, &sealed_with)?),
            assignee_id: Set(None),
            due_at: Set(due_days.map(|days| at + TimeDelta::days(days))),
            done_at: Set(None),
            done_by_id: Set(None),
            created_by_id: Set(cell.user_id().to_owned()),
            created_by_name: Set(cell.user_name().to_owned()),
            created_at: Set(at),
        });
    }
    let added = tasks.len();
    if added == 0 {
        return Err(too_many());
    }
    Entity::insert_many(tasks)
        .exec_without_returning(&transaction)
        .await?;
    mark_case_active(&transaction, &case_id).await?;
    let events: Vec<Done<'_>> = vec![("TASK_ADDED", None); added];
    add_events(&transaction, &cell, &case_id, &events).await?;
    transaction.commit().await?;

    let item = complete_case(db, &case_id).await?;
    let answer = Json(json!({ "item": item, "added": added }));
    Ok((StatusCode::CREATED, answer).into_response())
}

fn task_not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.wellbeing_task_not_found")
}

/// `PATCH /wellbeing/cases/{case_id}/tasks/{task_id}`: `{ done }`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TaskInPath { case_id, task_id }): Path<TaskInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    // A case they may not know of has no task either.
    locked(&transaction, &cell, &case_id)
        .await
        .map_err(as_unknown_task)?;
    let task = Entity::find_by_id(task_id.as_str())
        .filter(Column::CaseId.eq(case_id.as_str()))
        .one(&transaction)
        .await?
        .ok_or_else(task_not_found)?;
    let done = sent.get("done").and_then(|done| done.as_bool());
    let done = done.ok_or_else(|| bad_request("api.wellbeing_task_state_required"))?;
    if done != task.done_at.is_some() {
        let task = ActiveModel {
            id: Set(task_id),
            done_at: Set(done.then(now)),
            done_by_id: Set(done.then(|| cell.user_id().to_owned())),
            ..Default::default()
        };
        task.update(&transaction).await?;
        mark_case_active(&transaction, &case_id).await?;
        let kind = if done { "TASK_DONE" } else { "TASK_REOPENED" };
        add_events(&transaction, &cell, &case_id, &[(kind, None)]).await?;
    }
    transaction.commit().await?;
    Ok(Json(json!({ "item": complete_case(db, &case_id).await? })).into_response())
}

fn as_unknown_task(failure: Failure) -> Failure {
    match failure {
        Failure::Refused(..) => task_not_found(),
        failure => failure,
    }
}

/// `DELETE /wellbeing/cases/{case_id}/tasks/{task_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TaskInPath { case_id, task_id }): Path<TaskInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    locked(&transaction, &cell, &case_id)
        .await
        .map_err(as_unknown_task)?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(task_id))
        .filter(Column::CaseId.eq(case_id.as_str()))
        .exec(&transaction)
        .await?;
    if removed.rows_affected == 0 {
        return Err(task_not_found());
    }
    add_events(&transaction, &cell, &case_id, &[("TASK_REMOVED", None)]).await?;
    transaction.commit().await?;
    Ok(Json(json!({ "item": complete_case(db, &case_id).await? })).into_response())
}
