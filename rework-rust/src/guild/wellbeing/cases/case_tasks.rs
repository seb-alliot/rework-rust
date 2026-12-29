//! `/wellbeing/cases/{case_id}/tasks`: what the cell plans to do about a case.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{http::request::Request as Page, prelude::*, utils::aliases::ADb};

use super::{
    CaseInPath,
    case_plans::{room, too_many},
    case_record::{LockedCase, add_events, context, locked, mark_case_active},
    whole_case::case_answer,
};
use crate::{Cell, formulaires::CaseTask, refused, sealed};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::is_discord_id,
    sent_values::{cut_text, text},
};
use entities_support::wellbeing_case_task::{ActiveModel, Column, Entity};
use form_shared::sent_columns::checked;
use guild_core::access::{InGuild, Own};

#[derive(Deserialize)]
pub struct TaskInPath {
    case_id: String,
    task_id: String,
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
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

    let transaction = request.db_atomic().await?;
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
) -> Result<LockedCase, Failure> {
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

    case_answer(db, &case_id, StatusCode::CREATED, None).await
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
    let done_at = search!(Entity => Id eq task_id.as_str(), CaseId eq case_id.as_str())
        .into_select()
        .select_only()
        .column(Column::DoneAt)
        .into_tuple::<Option<NaiveDateTime>>()
        .one(&transaction)
        .await?
        .ok_or_else(task_not_found)?;
    let done = sent.get("done").and_then(|done| done.as_bool());
    let done = done.ok_or_else(|| bad_request("api.wellbeing_task_state_required"))?;
    if done != done_at.is_some() {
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
    case_answer(db, &case_id, StatusCode::OK, None).await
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
    case_answer(db, &case_id, StatusCode::OK, None).await
}
