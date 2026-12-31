//! `POST /wellbeing/cases/{case_id}/plan`: the usual tasks of the cell, put in a case
//! together.
use runique::{
    chrono::TimeDelta,
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
    translation::tf,
};

use crate::{
    Cell,
    cases::{
        CaseInPath,
        case_record::{Done, add_events, context, locked, mark_case_active},
        reading::whole_case::case_answer,
    },
    sealed,
    setup::customization::{PlanStep, steps_of_plan},
};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, text};
use entities_support::wellbeing_case_task::{ActiveModel, Entity};
use guild_core::access::Own;

const MOST_TASKS: u64 = 30;

pub(in crate::cases) fn too_many() -> Failure {
    let why = tf("api.wellbeing_tasks_full", &[&MOST_TASKS.to_string()]);
    Failure::wrong_saying(&why)
}

/// How many tasks the case may still take.
pub(in crate::cases) async fn room(
    transaction: &DatabaseTransaction,
    case_id: &str,
) -> Result<u64, DbErr> {
    let count = search!(Entity => CaseId eq case_id)
        .into_select()
        .count(transaction)
        .await?;
    Ok(MOST_TASKS.saturating_sub(count))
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
    let steps = steps_of_plan(cell.config.as_ref(), plan)
        .ok_or_else(|| Failure::unknown("api.wellbeing_plan_not_found"))?;
    let added = add_plan(&transaction, &cell, &case_id, &steps).await?;
    if added == 0 {
        return Err(too_many());
    }
    mark_case_active(&transaction, &case_id).await?;
    transaction.commit().await?;

    case_answer(db, &case_id, StatusCode::CREATED, Some(added)).await
}

/// Adds the steps of a plan to a case already locked, as many as it may still take, and
/// says how many. Its history has a line for each.
// Bot: wellbeingTaskPlans.ts, `addPlanTasks`.
pub(in crate::cases) async fn add_plan(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    case_id: &str,
    steps: &[PlanStep<'_>],
) -> Result<usize, Failure> {
    let at = now();
    let tasks = steps.iter().map(|step| {
        let due_at = step.due_days.map(|days| at + TimeDelta::days(days));
        (step.label, due_at)
    });
    let added = add_many(transaction, cell, case_id, tasks.collect()).await?;
    let events: Vec<Done<'_>> = vec![("TASK_ADDED", None); added];
    add_events(transaction, cell, case_id, &events).await?;
    Ok(added)
}

/// Adds `tasks`, with the day each one is due, as many as the case may still take. Says
/// how many: the caller writes it in the history.
pub(in crate::cases) async fn add_many(
    transaction: &DatabaseTransaction,
    cell: &Cell,
    case_id: &str,
    tasks: Vec<(&str, Option<NaiveDateTime>)>,
) -> Result<usize, Failure> {
    let room = room(transaction, case_id).await?;
    let (at, sealed_with) = (now(), context(case_id));
    let mut added = Vec::new();
    for (label, due_at) in tasks.into_iter().take(room as usize) {
        added.push(ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            case_id: Set(case_id.to_owned()),
            label: Set(sealed(label, &sealed_with)?),
            assignee_id: Set(None),
            due_at: Set(due_at),
            done_at: Set(None),
            done_by_id: Set(None),
            created_by_id: Set(cell.user_id().to_owned()),
            created_by_name: Set(cell.user_name().to_owned()),
            created_at: Set(at),
        });
    }
    let count = added.len();
    if count > 0 {
        Entity::insert_many(added)
            .exec_without_returning(transaction)
            .await?;
    }
    Ok(count)
}
