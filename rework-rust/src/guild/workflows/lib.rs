//! `/api/dashboard/guilds/{guild_id}/workflows`: the automations of a server,
//! a graph of nodes the bot runs when its trigger happens.
//!
//! The database is read and written here, and a graph checked before it is saved
//! (`checking`). Only its trial (`/workflows/test`) is asked of the bot.
pub mod answering;
mod auto_response_writes;
pub mod auto_responses;
pub mod checking;
pub mod effects;
pub mod engine;
pub mod executions;
pub mod formulaires;
pub mod graph;
pub mod kept;
mod routes;
mod sent_workflow;
pub mod state;
pub mod values;
mod workflow_writes;

use crate::sent_workflow::CompleteWorkflow;
use runique::prelude::Serialize;
use runique::sea_orm::DerivePartialModel;
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
    translation::t,
};

use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use checking::Issue;
use entities_automations::workflow;
use guild_core::{
    access::{Doing, InGuild, Own},
    features::sections::{self, Sections},
    journal,
    network::data_server,
};
use sent_workflow::{complete_workflow, graph_in};
use workflow_writes::{change, create, remove, switch};

pub use routes::routes;
pub use workflow_writes::{delete, duplicate, switch_workflow};

/// The module, and its section.
const WORKFLOWS: &str = "workflows";

/// A member let in the workflows.
struct Entered {
    /// The server whose data theirs uses, where the workflows are kept.
    data_id: String,
    /// What the others put in a graph is checked against their own rights on
    /// Discord.
    is_admin: bool,
}

/// Refuses a server where the module is off, and what the member may not do
/// there. "Configure" and "Delete" are two rights: who sets the automations
/// doesn't remove them for all that.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<Entered, Failure> {
    let rights = Sections::of(db, member, WORKFLOWS).await?.rights(WORKFLOWS);
    let is_admin = member.access.can_manage_settings();
    if !is_admin {
        let may = match doing {
            Doing::Reading => rights.can_view,
            Doing::Writing => rights.can_configure,
            Doing::Removing => rights.can_delete,
        };
        if !may {
            return Err(match doing {
                Doing::Reading => sections::closed(WORKFLOWS),
                Doing::Writing | Doing::Removing => sections::admins_only(),
            });
        }
        // Hiding the section in the menu isn't enough: a right to configure
        // without the one to see doesn't open the workflows.
        if !rights.can_view {
            return Err(refused(StatusCode::FORBIDDEN, "api.workflow_view_closed"));
        }
    }
    Ok(Entered {
        data_id: data_server(db, &member.guild_id).await,
        is_admin,
    })
}

#[derive(Deserialize)]
pub struct WorkflowInPath {
    workflow_id: String,
}

#[derive(Serialize)]
pub struct WorkflowsAnswer<'a> {
    pub workflows: Vec<ListedWorkflow<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedWorkflow<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub enabled: bool,
    pub trigger_type: &'a str,
    pub trigger_event: &'a str,
    pub run_count: i32,
    pub success_count: i32,
    pub failure_count: i32,
    pub last_run_at: Option<String>,
    pub last_error: Option<&'a str>,
    pub updated_at: String,
}

/// A workflow without its graph, which stays in the database.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "workflow::Entity")]
struct Listed {
    id: String,
    name: String,
    description: Option<String>,
    enabled: bool,
    trigger_type: String,
    trigger_event: String,
    run_count: i32,
    success_count: i32,
    failure_count: i32,
    last_run_at: Option<NaiveDateTime>,
    last_error: Option<String>,
    updated_at: NaiveDateTime,
}

/// `GET /workflows`: the last changed first, without their graphs.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?.data_id;
    let workflows = search!(workflow::Entity => GuildId eq data_id, desc UpdatedAt)
        .into_select()
        .into_partial_model::<Listed>()
        .all(db)
        .await?;
    let workflows: Vec<_> = workflows
        .iter()
        .map(|workflow| ListedWorkflow {
            id: &workflow.id,
            name: &workflow.name,
            description: workflow.description.as_deref(),
            enabled: workflow.enabled,
            trigger_type: &workflow.trigger_type,
            trigger_event: &workflow.trigger_event,
            run_count: workflow.run_count,
            success_count: workflow.success_count,
            failure_count: workflow.failure_count,
            last_run_at: workflow.last_run_at.as_ref().map(iso_date),
            last_error: workflow.last_error.as_deref(),
            updated_at: iso_date(&workflow.updated_at),
        })
        .collect();
    Ok(Json(WorkflowsAnswer { workflows }).into_response())
}

#[derive(Serialize)]
pub struct WorkflowAnswer<'a> {
    pub workflow: CompleteWorkflow<'a>,
}

/// `GET /workflows/{workflow_id}`: a workflow and its graph, for the editor.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WorkflowInPath { workflow_id }): Path<WorkflowInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?.data_id;
    let workflow = search!(workflow::Entity => Id eq workflow_id, GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(not_found)?;
    Ok(Json(WorkflowAnswer {
        workflow: complete_workflow(&workflow),
    })
    .into_response())
}

#[derive(Serialize)]
pub struct IssuesAnswer<'a> {
    pub issues: Vec<Issue<'a>>,
}

/// `POST /workflows/validate`: what is wrong in the graph being drawn.
pub async fn validate(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let graph = graph_in(&body)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.workflow_graph_invalid"))?;
    let graph = checking::graph_of(&graph)?;
    let issues = checking::issues_of(&graph);
    Ok(Json(IssuesAnswer { issues }).into_response())
}

fn answer_success() -> Response {
    Json(json!({ "success": true })).into_response()
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.workflow_not_found")
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// Writes in the server's journal. What was done stays done without it.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Workflows",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}
