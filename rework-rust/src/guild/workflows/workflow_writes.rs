//! Creating an automation, changing it, switching it and removing it.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::TransactionTrait,
};

use super::{
    Doing, Entered, WorkflowInPath, answer_success, enter, not_found, note,
    sent_workflow::{Sent, complete_workflow},
};
use crate::checking::{self, StepWarning, Trigger};
use base_database::{data_server::data_server, db::now};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_automations::{workflow, workflow_sweep as sweep};
use guild_core::access::{InGuild, Own};

pub(super) const USUAL_NAME: &str = "Workflow";

/// `POST /workflows`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let entered = enter(&engine.db, &member, Doing::Writing).await?;
    let (workflow, warnings) = add(&engine, &member, entered, Sent::read(&body)?).await?;
    let answer = json!({ "workflow": complete_workflow(&workflow), "warnings": warnings });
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
    let copied: Option<(String, Option<String>, Value)> = search!(workflow::Entity =>
        Id eq workflow_id, GuildId eq entered.data_id.as_str())
    .into_select()
    .select_only()
    .columns([
        workflow::Column::Name,
        workflow::Column::Description,
        workflow::Column::Graph,
    ])
    .into_tuple()
    .one(db)
    .await?;
    let (name, description, graph) = copied.ok_or_else(not_found)?;
    let sent = Sent::read(&json!({
        "name": named(&name),
        "description": description,
        "enabled": false,
        "graph": graph,
    }))?;
    add(engine, member, entered, sent).await?;
    Ok(())
}

/// Writes a new workflow once its graph is accepted, with what the bot won't be able to do.
async fn add(
    engine: &AEngine,
    member: &InGuild,
    entered: Entered,
    sent: Sent,
) -> Result<(workflow::Model, Vec<StepWarning>), Failure> {
    let db = &engine.db;
    let accepted = checking::accepted(engine, member, &entered, &sent.graph).await?;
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
    forget(engine, member).await;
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
    let accepted = checking::accepted(&engine, &member, &entered, &sent.graph).await?;
    let Trigger { kind, event } = accepted.trigger;
    let enabled = sent.enabled;
    let transaction = db.begin().await?;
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
        .filter(workflow::Column::GuildId.eq(entered.data_id))
        .exec_with_returning(&transaction)
        .await?;
    let workflow = changed.first().ok_or_else(not_found)?;
    if !enabled {
        forget_sweep(&transaction, &workflow_id).await?;
    }
    transaction.commit().await?;
    forget(&engine, &member).await;
    let details = format!("« {} », actif : {}.", workflow.name, workflow.enabled);
    note(db, &member, "Mise à jour workflow", &details).await;
    let answer = json!({ "workflow": complete_workflow(workflow), "warnings": accepted.warnings });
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
    switch_workflow(&engine, &member, &workflow_id, enabled).await?;
    Ok(answer_success())
}

/// Turns a workflow on or off.
pub async fn switch_workflow(
    engine: &AEngine,
    member: &InGuild,
    workflow_id: &str,
    enabled: bool,
) -> Result<(), Failure> {
    let db = &engine.db;
    let entered = enter(db, member, Doing::Writing).await?;
    let transaction = db.begin().await?;
    let changed = workflow::Entity::update_many()
        .set(workflow::ActiveModel {
            enabled: Set(enabled),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(workflow::Column::Id.eq(workflow_id))
        .filter(workflow::Column::GuildId.eq(entered.data_id))
        .exec(&transaction)
        .await?;
    if changed.rows_affected == 0 {
        return Err(not_found());
    }
    if !enabled {
        forget_sweep(&transaction, workflow_id).await?;
    }
    transaction.commit().await?;
    forget(engine, member).await;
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
    Ok(answer_success())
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
    forget(engine, member).await;
    let details = format!("Workflow {workflow_id} supprimé.");
    note(db, member, "Suppression workflow", &details).await;
    Ok(())
}

/// Makes the bots read again which events start something. The main server of a network has
/// the list for all of them: theirs alone would leave it as it was for a minute.
// Bot: only the server the change came from was emptied.
async fn forget(engine: &AEngine, member: &InGuild) {
    let here = member.guild_id.as_str();
    forget_server_at_once(engine, here).await;
    let data_id = data_server(&engine.db, here).await;
    if data_id != here {
        forget_server_at_once(engine, &data_id).await;
    }
}

/// Forgets how far the sweep of the seniority and inactivity triggers went.
/// Turned on again months later, the workflow would otherwise start at once
/// for every member who passed the threshold meanwhile.
async fn forget_sweep<C: ConnectionTrait>(db: &C, workflow_id: &str) -> Result<(), DbErr> {
    sweep::Entity::delete_many()
        .filter(sweep::Column::WorkflowId.eq(workflow_id))
        .exec(db)
        .await?;
    Ok(())
}
