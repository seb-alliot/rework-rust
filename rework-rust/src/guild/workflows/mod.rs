//! `/api/dashboard/guilds/{guild_id}/workflows`: the automations of a server,
//! a graph of nodes the bot runs when its trigger happens.
//!
//! The database is read and written here. The bot is asked what only it knows:
//! whether a graph is valid, and whether its author may put in it what it does.
//! The test of a graph (`/workflows/test`) needs the engine: the bot answers it.
pub mod auto_responses;
mod checked_by_bot;
pub mod executions;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use self::checked_by_bot::Trigger;
use super::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
    network::data_server,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::now, format::iso_date, request::JsonBody, response::Failure, sent_values::cut},
    entities::{workflow, workflow_sweep as sweep},
};

/// The module, and its section.
const WORKFLOWS: &str = "workflows";
const LONGEST_NAME: usize = 100;
const LONGEST_DESCRIPTION: usize = 500;
const USUAL_NAME: &str = "Workflow";

/// What the member is about to do.
#[derive(Clone, Copy)]
enum Doing {
    Reading,
    /// Saving, turning on or off, and validating a graph.
    Writing,
    Removing,
}

/// A member let in the workflows.
struct Entered {
    /// The server whose data theirs uses, where the workflows are kept.
    data_id: String,
    /// The member, when they aren't an administrator: what they put in a graph
    /// is then checked against their own rights on Discord.
    author: Option<String>,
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
        author: (!is_admin).then(|| member.session.user_id.clone()),
    })
}

#[derive(Deserialize)]
pub struct WorkflowInPath {
    workflow_id: String,
}

/// `GET /workflows`: the last changed first, without their graphs.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?.data_id;
    let workflows = workflow::Entity::find()
        .filter(workflow::Column::GuildId.eq(data_id))
        .order_by_desc(workflow::Column::UpdatedAt)
        .all(db)
        .await?;
    let workflows: Vec<Value> = workflows
        .iter()
        .map(|workflow| {
            json!({
                "id": workflow.id,
                "name": workflow.name,
                "description": workflow.description,
                "enabled": workflow.enabled,
                "triggerType": workflow.trigger_type,
                "triggerEvent": workflow.trigger_event,
                "runCount": workflow.run_count,
                "successCount": workflow.success_count,
                "failureCount": workflow.failure_count,
                "lastRunAt": workflow.last_run_at.as_ref().map(iso_date),
                "lastError": workflow.last_error,
                "updatedAt": iso_date(&workflow.updated_at),
            })
        })
        .collect();
    Ok(Json(json!({ "workflows": workflows })).into_response())
}

/// `GET /workflows/{workflow_id}`: a workflow and its graph, for the editor.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WorkflowInPath { workflow_id }): Path<WorkflowInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?.data_id;
    let workflow = workflow::Entity::find_by_id(workflow_id)
        .filter(workflow::Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    Ok(Json(json!({ "workflow": whole(&workflow) })).into_response())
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
    let issues = checked_by_bot::issues_of(&graph).await?;
    Ok(Json(json!({ "issues": issues })).into_response())
}

/// `POST /workflows`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let entered = enter(&engine.db, &member, Doing::Writing).await?;
    let (workflow, warnings) = add(&engine, &member, entered, Sent::read(&body)?).await?;
    let answer = json!({ "workflow": whole(&workflow), "warnings": warnings });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// A copy of a workflow, turned off, under the name `named` makes of its own.
pub async fn duplicate(
    engine: &AEngine,
    member: &InGuild,
    workflow_id: &str,
    named: impl FnOnce(&str) -> String,
) -> Result<(), Failure> {
    let db = &engine.db;
    let entered = enter(db, member, Doing::Writing).await?;
    let copied = workflow::Entity::find_by_id(workflow_id)
        .filter(workflow::Column::GuildId.eq(entered.data_id.as_str()))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let sent = Sent::read(&json!({
        "name": named(&copied.name),
        "description": copied.description,
        "enabled": false,
        "graph": copied.graph,
    }))?;
    add(engine, member, entered, sent).await?;
    Ok(())
}

/// Writes a new workflow once the bot accepted its graph, with what it warns about.
async fn add(
    engine: &AEngine,
    member: &InGuild,
    entered: Entered,
    sent: Sent,
) -> Result<(workflow::Model, Vec<Value>), Failure> {
    let db = &engine.db;
    let accepted =
        checked_by_bot::accepted(&member.guild_id, &sent.graph, entered.author.as_deref()).await?;
    let Trigger { kind, event } = accepted.trigger;
    let workflow = workflow::ActiveModel {
        guild_id: Set(entered.data_id),
        name: Set(sent.name),
        description: Set(sent.description),
        enabled: Set(sent.enabled),
        trigger_type: Set(kind),
        trigger_event: Set(event),
        graph: Set(sent.graph),
        created_by_id: Set(Some(member.session.user_id.clone())),
        ..Default::default()
    }
    .insert(db)
    .await?;
    forget_server_at_once(engine, &member.guild_id).await;
    let details = format!("« {} » sur {}.", workflow.name, workflow.trigger_type);
    note(db, member, "Création workflow", &details).await;
    Ok((workflow, accepted.warnings))
}

/// `PUT /workflows/{workflow_id}`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(WorkflowInPath { workflow_id }): Path<WorkflowInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let entered = enter(db, &member, Doing::Writing).await?;
    let sent = Sent::read(&body)?;
    let accepted =
        checked_by_bot::accepted(&member.guild_id, &sent.graph, entered.author.as_deref()).await?;
    let Trigger { kind, event } = accepted.trigger;
    let enabled = sent.enabled;
    // Only what the editor sets: the counts the engine keeps meanwhile stay.
    let changed = workflow::Entity::update_many()
        .set(workflow::ActiveModel {
            name: Set(sent.name),
            description: Set(sent.description),
            enabled: Set(enabled),
            trigger_type: Set(kind),
            trigger_event: Set(event),
            graph: Set(sent.graph),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(workflow::Column::Id.eq(workflow_id.as_str()))
        .filter(workflow::Column::GuildId.eq(entered.data_id.as_str()))
        .exec(db)
        .await?;
    if changed.rows_affected == 0 {
        return Err(not_found());
    }
    if !enabled {
        forget_sweep(db, &workflow_id).await?;
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    // Removed meanwhile by someone else: there is nothing left to show.
    let workflow = workflow::Entity::find_by_id(workflow_id)
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let details = format!("« {} », actif : {}.", workflow.name, workflow.enabled);
    note(db, &member, "Mise à jour workflow", &details).await;
    let answer = json!({ "workflow": whole(&workflow), "warnings": accepted.warnings });
    Ok(Json(answer).into_response())
}

/// `POST /workflows/{workflow_id}/toggle`: turns a workflow on or off.
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(WorkflowInPath { workflow_id }): Path<WorkflowInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let enabled = body.get("enabled") == Some(&Value::Bool(true));
    turn(&engine, &member, &workflow_id, enabled).await?;
    Ok(done())
}

/// Turns a workflow on or off.
pub async fn turn(
    engine: &AEngine,
    member: &InGuild,
    workflow_id: &str,
    enabled: bool,
) -> Result<(), Failure> {
    let db = &engine.db;
    let entered = enter(db, member, Doing::Writing).await?;
    let changed = workflow::Entity::update_many()
        .set(workflow::ActiveModel {
            enabled: Set(enabled),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(workflow::Column::Id.eq(workflow_id))
        .filter(workflow::Column::GuildId.eq(entered.data_id))
        .exec(db)
        .await?;
    if changed.rows_affected == 0 {
        return Err(not_found());
    }
    if !enabled {
        forget_sweep(db, workflow_id).await?;
    }
    forget_server_at_once(engine, &member.guild_id).await;
    let details = if enabled {
        "Workflow activé."
    } else {
        "Workflow désactivé."
    };
    note(db, member, "Bascule workflow", details).await;
    Ok(())
}

/// `DELETE /workflows/{workflow_id}`: its executions go with it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(WorkflowInPath { workflow_id }): Path<WorkflowInPath>,
) -> Result<Response, Failure> {
    delete(&engine, &member, &workflow_id).await?;
    Ok(done())
}

/// Deletes a workflow, with its executions.
pub async fn delete(engine: &AEngine, member: &InGuild, workflow_id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let entered = enter(db, member, Doing::Removing).await?;
    let removed = workflow::Entity::delete_many()
        .filter(workflow::Column::Id.eq(workflow_id))
        .filter(workflow::Column::GuildId.eq(entered.data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_found());
    }
    forget_server_at_once(engine, &member.guild_id).await;
    let details = format!("Workflow {workflow_id} supprimé.");
    note(db, member, "Suppression workflow", &details).await;
    Ok(())
}

/// What the editor saves.
struct Sent {
    name: String,
    description: Option<String>,
    enabled: bool,
    graph: Value,
}

impl Sent {
    fn read(body: &Value) -> Result<Self, Failure> {
        let missing = || {
            refused(
                StatusCode::BAD_REQUEST,
                "api.workflow_name_or_graph_missing",
            )
        };
        let graph = graph_in(body).ok_or_else(missing)?;
        let name = body
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(missing)?;
        let name = cut(name.trim(), LONGEST_NAME);
        let description = body.get("description").and_then(Value::as_str);
        Ok(Self {
            name: if name.is_empty() { USUAL_NAME } else { name }.to_string(),
            description: description.map(|text| cut(text, LONGEST_DESCRIPTION).to_string()),
            enabled: body.get("enabled") == Some(&Value::Bool(true)),
            graph,
        })
    }
}

/// The graph sent, reduced to its nodes and its edges; `None` when it has not
/// that shape.
fn graph_in(body: &Value) -> Option<Value> {
    let graph = body.get("graph")?;
    let (nodes, edges) = (graph.get("nodes")?, graph.get("edges")?);
    (graph.is_object() && nodes.is_array() && edges.is_array())
        .then(|| json!({ "nodes": nodes, "edges": edges }))
}

fn whole(workflow: &workflow::Model) -> Value {
    json!({
        "id": workflow.id,
        "guildId": workflow.guild_id,
        "name": workflow.name,
        "description": workflow.description,
        "enabled": workflow.enabled,
        "triggerEvent": workflow.trigger_event,
        "triggerType": workflow.trigger_type,
        "graph": workflow.graph,
        "createdById": workflow.created_by_id,
        "runCount": workflow.run_count,
        "successCount": workflow.success_count,
        "failureCount": workflow.failure_count,
        "lastRunAt": workflow.last_run_at.as_ref().map(iso_date),
        "lastError": workflow.last_error,
        "createdAt": iso_date(&workflow.created_at),
        "updatedAt": iso_date(&workflow.updated_at),
    })
}

/// Forgets how far the sweep of the seniority and inactivity triggers went.
/// Turned on again months later, the workflow would otherwise start at once
/// for every member who passed the threshold meanwhile.
async fn forget_sweep(db: &ADb, workflow_id: &str) -> Result<(), DbErr> {
    sweep::Entity::delete_many()
        .filter(sweep::Column::WorkflowId.eq(workflow_id))
        .exec(db)
        .await?;
    Ok(())
}

fn done() -> Response {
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
