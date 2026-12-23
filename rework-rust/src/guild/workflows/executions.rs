//! `/workflows/executions`: what the workflows of a server did, step by step.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{Doing, enter, refused};
use crate::{
    common::{format::iso_date, request::non_empty, response::Failure, sent_values::date_in},
    entities::{workflow_execution as execution, workflow_execution_step as step},
    guild::access::InGuild,
};

const STATUSES: [&str; 5] = ["RUNNING", "WAITING", "COMPLETED", "FAILED", "CANCELLED"];
const FAILED_STEP: &str = "ERROR";
const USUAL_PAGE: u64 = 25;
const LONGEST_PAGE: u64 = 100;

/// What the journal shows. What can't be read is ignored: an empty list would
/// look like no execution at all.
#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, rename = "workflowId", deserialize_with = "non_empty")]
    workflow_id: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    status: Option<String>,
    /// The page that follows starts strictly before the last execution read.
    #[serde(default, deserialize_with = "non_empty")]
    before: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    take: Option<String>,
}

/// `GET /workflows/executions`: the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?.data_id;
    let mut executions = execution::Entity::find()
        .filter(execution::Column::GuildId.eq(data_id))
        .order_by_desc(execution::Column::StartedAt)
        .limit(page_of(asked.take.as_deref()));
    if let Some(workflow_id) = asked.workflow_id {
        executions = executions.filter(execution::Column::WorkflowId.eq(workflow_id));
    }
    let status = asked.status.as_deref();
    if let Some(status) = STATUSES.into_iter().find(|known| Some(*known) == status) {
        executions = executions.filter(execution::Column::Status.eq(status));
    }
    if let Some(before) = asked.before.as_deref().and_then(date_in) {
        executions = executions.filter(execution::Column::StartedAt.lt(before));
    }
    let executions = executions.all(db).await?;
    let failed = failed_steps(db, &executions).await?;
    let executions: Vec<Value> = executions
        .iter()
        .map(|execution| {
            json!({
                "id": execution.id,
                "workflowId": execution.workflow_id,
                "status": execution.status,
                "error": execution.error,
                "nodeVisits": execution.node_visits,
                "iterations": execution.iterations,
                "resumeAt": execution.resume_at.as_ref().map(iso_date),
                "startedAt": iso_date(&execution.started_at),
                "completedAt": execution.completed_at.as_ref().map(iso_date),
                // The node that failed: a failure is understood without opening
                // the replay.
                "failedStep": failed.get(&execution.id),
            })
        })
        .collect();
    Ok(Json(json!({ "executions": executions })).into_response())
}

/// As JavaScript reads it: what isn't a number, or is 0, gives the usual page.
fn page_of(asked: Option<&str>) -> u64 {
    let asked = asked.and_then(|asked| asked.trim().parse::<f64>().ok());
    match asked {
        Some(asked) if asked.is_finite() && asked != 0.0 => {
            asked.trunc().clamp(1.0, LONGEST_PAGE as f64) as u64
        }
        _ => USUAL_PAGE,
    }
}

/// For each execution that has one, the kind of its last node that failed.
async fn failed_steps(
    db: &ADb,
    executions: &[execution::Model],
) -> Result<HashMap<String, String>, DbErr> {
    if executions.is_empty() {
        return Ok(HashMap::new());
    }
    let steps: Vec<(String, String)> = step::Entity::find()
        .select_only()
        .columns([step::Column::ExecutionId, step::Column::NodeType])
        .filter(step::Column::ExecutionId.is_in(executions.iter().map(|one| one.id.as_str())))
        .filter(step::Column::Status.eq(FAILED_STEP))
        .order_by_desc(step::Column::Order)
        .into_tuple()
        .all(db)
        .await?;
    let mut failed = HashMap::new();
    for (execution_id, node) in steps {
        // The first read is the last that ran.
        failed.entry(execution_id).or_insert(node);
    }
    Ok(failed)
}

#[derive(Deserialize)]
pub struct ExecutionInPath {
    execution_id: String,
}

/// `GET /workflows/executions/{execution_id}`: an execution and its steps, in
/// the order they ran, for the replay.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ExecutionInPath { execution_id }): Path<ExecutionInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?.data_id;
    let execution = execution::Entity::find_by_id(execution_id)
        .filter(execution::Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.workflow_execution_not_found"))?;
    let steps = step::Entity::find()
        .filter(step::Column::ExecutionId.eq(execution.id.as_str()))
        .order_by_asc(step::Column::Order)
        .all(db)
        .await?;
    let steps: Vec<Value> = steps
        .iter()
        .map(|step| {
            json!({
                "id": step.id,
                "executionId": step.execution_id,
                "order": step.order,
                "nodeId": step.node_id,
                "nodeType": step.node_type,
                "status": step.status,
                "inputs": step.inputs,
                "outputs": step.outputs,
                "error": step.error,
                "durationMs": step.duration_ms,
                "startedAt": iso_date(&step.started_at),
            })
        })
        .collect();
    Ok(Json(json!({ "execution": {
        "id": execution.id,
        "workflowId": execution.workflow_id,
        "guildId": execution.guild_id,
        "status": execution.status,
        "triggerPayload": execution.trigger_payload,
        "context": execution.context,
        "currentNodeId": execution.current_node_id,
        "loopStack": execution.loop_stack,
        "resumeAt": execution.resume_at.as_ref().map(iso_date),
        "nodeVisits": execution.node_visits,
        "iterations": execution.iterations,
        "error": execution.error,
        "startedAt": iso_date(&execution.started_at),
        "completedAt": execution.completed_at.as_ref().map(iso_date),
        "steps": steps,
    } }))
    .into_response())
}
