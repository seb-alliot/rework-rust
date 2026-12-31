//! The journal of the runs, the counters of each automation, and the word sent to who made it
//! when it breaks.
// Bot: workflowService.ts, `persistOutcome` and `closeInterruptedExecutions`.
use runique::{
    chrono::TimeDelta,
    prelude::{
        serde_json::{Value, to_value},
        *,
    },
    sea_orm::TransactionTrait,
};
use sea_query::ExprTrait;

use super::alert::{self, Broken};
use base_database::db::now;
use base_writing::sent_values::{cut_text, date_in};
use entities_automations::{
    workflow,
    workflow_execution::{ActiveModel, Column, Entity, Model},
    workflow_execution_step as step,
};
use guild_workflows::{
    engine::Finished,
    state::{Outcome, State, Step},
};

pub const RUNNING: &str = "RUNNING";
pub const WAITING: &str = "WAITING";
const COMPLETED: &str = "COMPLETED";
const FAILED: &str = "FAILED";

/// Far beyond what a run may last: past it, the bot that held it stopped on the way.
const LEASE: TimeDelta = TimeDelta::minutes(15);
/// The steps kept of one run.
const MOST_STEPS: usize = 200;
const LONGEST_ERROR: usize = 1000;
/// On the automation itself.
const LONGEST_LAST_ERROR: usize = 500;

/// The run being written down.
#[derive(Clone, Copy)]
pub struct Recorded<'a> {
    /// The server where it happened.
    pub here: &'a str,
    /// The server whose data `here` uses, which the row is kept under.
    pub data_id: &'a str,
    pub workflow_id: &'a str,
    /// What started it.
    pub payload: &'a Value,
    /// Its row, when there is one already: written before its first action, or before a wait.
    pub execution_id: Option<&'a str>,
    /// Whether it went on after a wait: the minute a scheduled automation fell on isn't
    /// written again.
    pub is_resumed: bool,
}

/// Until when a run that starts now is believed under way, in the `resume_at` of its row.
pub fn lease_end() -> NaiveDateTime {
    now() + LEASE
}

/// Writes that a run is under way, and gives its row.
pub(super) async fn open(db: &ADb, run: Recorded<'_>, begun: &State) -> Result<String, DbErr> {
    let changes = ActiveModel {
        status: Set(RUNNING.to_string()),
        context: Set(Some(written(begun)?)),
        resume_at: Set(Some(lease_end())),
        ..<ActiveModel as Default>::default()
    };
    add(db, run, changes).await
}

/// Writes what became of a run, with its steps, and gives its row.
pub async fn save(
    engine: &AEngine,
    run: Recorded<'_>,
    finished: &Finished,
) -> Result<String, DbErr> {
    let (status, resume_at, why) = match &finished.outcome {
        Outcome::Completed => (COMPLETED, None, None),
        Outcome::Failed(why) => (FAILED, None, Some(why.as_str())),
        Outcome::Suspended { resume_at } => (WAITING, Some(*resume_at), None),
    };
    let is_over = resume_at.is_none();
    let state = &finished.state;
    let changes = ActiveModel {
        status: Set(status.to_string()),
        context: Set(Some(written(state)?)),
        resume_at: Set(resume_at),
        node_visits: Set(state.node_visits),
        iterations: Set(state.iterations),
        error: Set(why.map(|why| cut_text(why, LONGEST_ERROR).to_string())),
        completed_at: Set(is_over.then(now)),
        ..<ActiveModel as Default>::default()
    };

    let transaction = engine.db.begin().await?;
    let id = match run.execution_id {
        Some(id) => {
            let changed = Entity::update_many()
                .set(changes)
                .filter(Column::Id.eq(id))
                .exec(&transaction)
                .await?;
            if changed.rows_affected == 0 {
                let why = format!("exécution {id} disparue");
                return Err(DbErr::RecordNotFound(why));
            }
            id.to_string()
        }
        None => add(&transaction, run, changes).await?,
    };
    add_steps(&transaction, &id, &finished.steps).await?;
    // A wait is neither a success nor a failure.
    let broken = if is_over {
        count(&transaction, run.workflow_id, why, ran_at(run)).await?
    } else {
        None
    };
    transaction.commit().await?;

    if let Some((broken, why)) = broken.zip(why) {
        alert::tell(engine, run.here, [run.workflow_id, &id], broken, why);
    }
    Ok(id)
}

/// Closes a run that nobody holds any more, for this reason. `execution` as it was read:
/// `false` when it changed since, and nothing is written.
pub async fn fail(engine: &AEngine, execution: &Model, why: &str) -> Result<bool, DbErr> {
    let changes = ActiveModel {
        status: Set(FAILED.to_string()),
        resume_at: Set(None),
        completed_at: Set(Some(now())),
        error: Set(Some(cut_text(why, LONGEST_ERROR).to_string())),
        ..<ActiveModel as Default>::default()
    };
    let transaction = engine.db.begin().await?;
    let closed = Entity::update_many()
        .set(changes)
        .filter(Column::Id.eq(execution.id.as_str()))
        .filter(Column::Status.eq(execution.status.as_str()))
        .filter(match execution.resume_at {
            Some(read) => Column::ResumeAt.eq(read),
            None => Column::ResumeAt.is_null(),
        })
        .exec(&transaction)
        .await?;
    if closed.rows_affected == 0 {
        return Ok(false);
    }
    let broken = count(&transaction, &execution.workflow_id, Some(why), None).await?;
    transaction.commit().await?;

    if let Some(broken) = broken {
        let context = execution.context.as_ref();
        let here = context.and_then(|context| context["originServer"].as_str());
        let here = here.unwrap_or(&execution.guild_id);
        let named = [execution.workflow_id.as_str(), execution.id.as_str()];
        alert::tell(engine, here, named, broken, why);
    }
    Ok(true)
}

fn written(state: &State) -> Result<Value, DbErr> {
    to_value(state).map_err(|error| DbErr::Json(error.to_string()))
}

async fn add<C: ConnectionTrait>(
    db: &C,
    run: Recorded<'_>,
    row: ActiveModel,
) -> Result<String, DbErr> {
    let row = ActiveModel {
        workflow_id: Set(run.workflow_id.to_string()),
        guild_id: Set(run.data_id.to_string()),
        trigger_payload: Set(Some(run.payload.clone())),
        ..row
    };
    Ok(row.insert(db).await?.id)
}

async fn add_steps<C: ConnectionTrait>(
    db: &C,
    execution_id: &str,
    steps: &[Step],
) -> Result<(), DbErr> {
    if steps.is_empty() {
        return Ok(());
    }
    let rows = steps.iter().take(MOST_STEPS).map(|done| step::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        execution_id: Set(execution_id.to_string()),
        order: Set(done.order),
        node_id: Set(done.node_id.clone()),
        node_type: Set(done.node_type.clone()),
        status: Set(done.status.as_str().to_string()),
        inputs: Set(Some(Value::Object(done.inputs.clone()))),
        outputs: Set(Some(Value::Object(done.outputs.clone()))),
        error: Set(done.error.clone()),
        duration_ms: Set(done.duration_ms),
        started_at: Set(now()),
    });
    step::Entity::insert_many(rows)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// When the automation is said to have run, `None` to leave it as it is. For a scheduled one
/// it is the minute it fell on, which keeps it from running twice the night the clocks go
/// back.
fn ran_at(run: Recorded<'_>) -> Option<NaiveDateTime> {
    match run.payload["firedAt"].as_str().and_then(date_in) {
        Some(_) if run.is_resumed => None,
        Some(fired_at) => Some(fired_at),
        None => Some(now()),
    }
}

/// Counts a run that is over, failed when there is a reason `why`; gives then the automation
/// as it was before.
async fn count<C: ConnectionTrait>(
    db: &C,
    workflow_id: &str,
    why: Option<&str>,
    ran_at: Option<NaiveDateTime>,
) -> Result<Option<Broken>, DbErr> {
    let before = if why.is_some() {
        Broken::read(db, workflow_id).await?
    } else {
        None
    };
    let mut changes = workflow::ActiveModel {
        last_error: Set(why.map(|why| cut_text(why, LONGEST_LAST_ERROR).to_string())),
        updated_at: Set(now()),
        ..<workflow::ActiveModel as Default>::default()
    };
    if let Some(ran_at) = ran_at {
        changes.last_run_at = Set(Some(ran_at));
    }
    let runs = workflow::Column::RunCount;
    let of_this_kind = if why.is_some() {
        workflow::Column::FailureCount
    } else {
        workflow::Column::SuccessCount
    };
    workflow::Entity::update_many()
        .set(changes)
        .col_expr(runs, Expr::col(runs).add(1))
        .col_expr(of_this_kind, Expr::col(of_this_kind).add(1))
        .filter(workflow::Column::Id.eq(workflow_id))
        .exec(db)
        .await?;
    Ok(before)
}
