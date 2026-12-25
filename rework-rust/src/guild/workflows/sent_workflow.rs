//! An automation as it is sent.
use runique::prelude::Serialize;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{refused, workflow_writes::USUAL_NAME};
use base::common::{
    web::{response::Failure, sent_values::cut_text},
    writing::format::iso_date,
};
use entities_automations::workflow;

pub(super) const LONGEST_NAME: usize = 100;

pub(super) const LONGEST_DESCRIPTION: usize = 500;

/// What the editor saves.
pub(super) struct Sent {
    pub(super) name: String,
    pub(super) description: Option<String>,
    pub(super) enabled: bool,
    pub(super) graph: Value,
}

impl Sent {
    pub(super) fn read(body: &Value) -> Result<Self, Failure> {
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
        let name = cut_text(name.trim(), LONGEST_NAME);
        let description = body.get("description").and_then(Value::as_str);
        Ok(Self {
            name: if name.is_empty() { USUAL_NAME } else { name }.to_string(),
            description: description.map(|text| cut_text(text, LONGEST_DESCRIPTION).to_string()),
            enabled: body.get("enabled") == Some(&Value::Bool(true)),
            graph,
        })
    }
}

/// The graph sent, reduced to its nodes and its edges; `None` when it has not
/// that shape.
pub(super) fn graph_in(body: &Value) -> Option<Value> {
    let graph = body.get("graph")?;
    let (nodes, edges) = (graph.get("nodes")?, graph.get("edges")?);
    (graph.is_object() && nodes.is_array() && edges.is_array())
        .then(|| json!({ "nodes": nodes, "edges": edges }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteWorkflow<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub enabled: bool,
    pub trigger_event: &'a str,
    pub trigger_type: &'a str,
    pub graph: &'a Value,
    pub created_by_id: Option<&'a str>,
    pub run_count: i32,
    pub success_count: i32,
    pub failure_count: i32,
    pub last_run_at: Option<String>,
    pub last_error: Option<&'a str>,
    pub created_at: String,
    pub updated_at: String,
}

pub(super) fn complete_workflow(workflow: &workflow::Model) -> CompleteWorkflow<'_> {
    CompleteWorkflow {
        id: &workflow.id,
        guild_id: &workflow.guild_id,
        name: &workflow.name,
        description: workflow.description.as_deref(),
        enabled: workflow.enabled,
        trigger_event: &workflow.trigger_event,
        trigger_type: &workflow.trigger_type,
        graph: &workflow.graph,
        created_by_id: workflow.created_by_id.as_deref(),
        run_count: workflow.run_count,
        success_count: workflow.success_count,
        failure_count: workflow.failure_count,
        last_run_at: workflow.last_run_at.as_ref().map(iso_date),
        last_error: workflow.last_error.as_deref(),
        created_at: iso_date(&workflow.created_at),
        updated_at: iso_date(&workflow.updated_at),
    }
}
