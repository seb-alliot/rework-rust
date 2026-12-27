//! `/workflows/executions`: what the workflows of a server did, step by step.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::{Doing, enter, refused};
use base_web::{request::non_empty, response::Failure};
use base_writing::{format::iso_date, sent_values::date_in};
use entities_automations::{workflow_execution as execution, workflow_execution_step as step};
use guild_core::access::InGuild;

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

#[derive(Serialize)]
pub struct ExecutionsAnswer<'a> {
    pub executions: Vec<ListedExecution<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedExecution<'a> {
    pub id: &'a str,
    pub workflow_id: &'a str,
    pub status: &'a str,
    pub error: Option<&'a str>,
    pub node_visits: i32,
    pub iterations: i32,
    pub resume_at: Option<String>,
    pub started_at: String,
    pub completed_at: Option<String>,
    pub failed_step: Option<&'a String>,
}

/// An execution without what it was given nor what it remembers, which only its
/// own page shows.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "execution::Entity")]
struct Listed {
    id: String,
    workflow_id: String,
    status: String,
    error: Option<String>,
    node_visits: i32,
    iterations: i32,
    resume_at: Option<NaiveDateTime>,
    started_at: NaiveDateTime,
    completed_at: Option<NaiveDateTime>,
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
    let executions = executions.into_partial_model::<Listed>().all(db).await?;
    let failed = failed_steps(db, &executions).await?;
    let executions: Vec<_> = executions
        .iter()
        .map(|execution| ListedExecution {
            id: &execution.id,
            workflow_id: &execution.workflow_id,
            status: &execution.status,
            error: execution.error.as_deref(),
            node_visits: execution.node_visits,
            iterations: execution.iterations,
            resume_at: execution.resume_at.as_ref().map(iso_date),
            started_at: iso_date(&execution.started_at),
            completed_at: execution.completed_at.as_ref().map(iso_date),
            failed_step: failed.get(&execution.id),
        })
        .collect();
    Ok(Json(ExecutionsAnswer { executions }).into_response())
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
async fn failed_steps(db: &ADb, executions: &[Listed]) -> Result<HashMap<String, String>, DbErr> {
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

#[derive(Serialize)]
pub struct ExecutionAnswer<'a> {
    pub execution: ShownExecution<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownExecution<'a> {
    pub id: &'a str,
    pub workflow_id: &'a str,
    pub guild_id: &'a str,
    pub status: &'a str,
    pub trigger_payload: Option<&'a Value>,
    pub context: Option<&'a Value>,
    pub current_node_id: Option<&'a str>,
    pub loop_stack: Option<&'a Value>,
    pub resume_at: Option<String>,
    pub node_visits: i32,
    pub iterations: i32,
    pub error: Option<&'a str>,
    pub started_at: String,
    pub completed_at: Option<String>,
    pub steps: Vec<ListedStep<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedStep<'a> {
    pub id: &'a str,
    pub execution_id: &'a str,
    pub order: i32,
    pub node_id: &'a str,
    pub node_type: &'a str,
    pub status: &'a str,
    pub inputs: Option<&'a Value>,
    pub outputs: Option<&'a Value>,
    pub error: Option<&'a str>,
    pub duration_ms: i32,
    pub started_at: String,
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
    let steps: Vec<_> = steps
        .iter()
        .map(|step| ListedStep {
            id: &step.id,
            execution_id: &step.execution_id,
            order: step.order,
            node_id: &step.node_id,
            node_type: &step.node_type,
            status: &step.status,
            inputs: step.inputs.as_ref(),
            outputs: step.outputs.as_ref(),
            error: step.error.as_deref(),
            duration_ms: step.duration_ms,
            started_at: iso_date(&step.started_at),
        })
        .collect();
    Ok(Json(ExecutionAnswer {
        execution: ShownExecution {
            id: &execution.id,
            workflow_id: &execution.workflow_id,
            guild_id: &execution.guild_id,
            status: &execution.status,
            trigger_payload: execution.trigger_payload.as_ref(),
            context: execution.context.as_ref(),
            current_node_id: execution.current_node_id.as_deref(),
            loop_stack: execution.loop_stack.as_ref(),
            resume_at: execution.resume_at.as_ref().map(iso_date),
            node_visits: execution.node_visits,
            iterations: execution.iterations,
            error: execution.error.as_deref(),
            started_at: iso_date(&execution.started_at),
            completed_at: execution.completed_at.as_ref().map(iso_date),
            steps,
        },
    })
    .into_response())
}
