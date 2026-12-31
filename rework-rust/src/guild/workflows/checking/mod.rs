//! Whether a graph may be saved or tried, said where it is asked, without the bot: its shape,
//! what its author may have the bot do, and what the bot won't be able to do as things are.
// Bot: workflowService.ts, `inspectGraphForSave`; packages/shared/src/workflow/validate.ts.
pub mod actions;
mod author_rights;
mod chosen;
pub mod found;
mod loops;
mod settings;
mod structure;
pub mod trial;
mod warnings;
mod wires;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::{Entered, graph::Graph};
use base_web::response::Failure;
use guild_core::access::InGuild;

pub use warnings::StepWarning;

/// More than a page can show.
const MOST_LISTED: usize = 500;

/// What triggers a workflow, kept beside its graph to find in one request the workflows an
/// event concerns.
pub struct Trigger {
    pub kind: String,
    pub event: String,
}

/// A graph that may be saved.
pub struct Accepted {
    pub trigger: Trigger,
    /// What the bot won't be able to do as things are: said, not refused.
    pub warnings: Vec<StepWarning>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Severity {
    Error,
    Warning,
}

/// Something wrong in a graph. In French whoever reads it: the editor finds its translation
/// by its code (`issue_text.js`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue<'a> {
    severity: Severity,
    code: &'static str,
    message: String,
    // Absent when they say nothing, as the checks of the editor write them.
    #[serde(skip_serializing_if = "Option::is_none")]
    node_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    edge_id: Option<&'a str>,
}

impl<'a> Issue<'a> {
    /// What keeps the graph from being saved.
    fn error(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            code,
            message: message.into(),
            node_id: None,
            edge_id: None,
        }
    }

    /// What is only told.
    fn warning(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(code, message)
        }
    }

    fn on(self, node_id: &'a str) -> Self {
        Self {
            node_id: Some(node_id),
            ..self
        }
    }

    fn on_wire(self, edge_id: &'a str) -> Self {
        Self {
            edge_id: Some(edge_id),
            ..self
        }
    }
}

/// The graph kept in `written`, refused when it isn't one.
pub fn graph_of(written: &Value) -> Result<Graph, Failure> {
    Graph::of(written).ok_or_else(|| invalid(Vec::new()))
}

/// All that is wrong in `graph`, for the editor.
pub fn issues_of(graph: &Graph) -> Vec<Issue<'_>> {
    let mut issues = structure::issues_of(graph);
    issues.truncate(MOST_LISTED);
    issues
}

/// Checks `sent` before it is saved on the server of `member`. A workflow acts with the
/// bot's rights: who isn't an administrator can't put in it a role above theirs, nor a
/// sanction they couldn't apply.
pub(crate) async fn accepted(
    engine: &AEngine,
    member: &InGuild,
    entered: &Entered,
    sent: &Value,
) -> Result<Accepted, Failure> {
    let graph = graph_of(sent)?;
    if !entered.is_admin {
        author_rights::check(member, &graph).await?;
    }
    let trigger = runnable(&graph)?;
    let warnings = warnings::of(engine, member, &entered.data_id, &graph).await;
    Ok(Accepted { trigger, warnings })
}

/// What starts `graph`, refused when something in it keeps it from running.
fn runnable(graph: &Graph) -> Result<Trigger, Failure> {
    let mut issues = structure::issues_of(graph);
    issues.extend(structure::paused_modules(graph));
    issues.retain(|issue| issue.severity == Severity::Error);
    if !issues.is_empty() {
        return Err(invalid(issues));
    }
    let trigger = graph.trigger().and_then(|node| {
        let event = crate::graph::catalog::node(&node.kind)?.event.clone()?;
        Some(Trigger {
            kind: node.kind.clone(),
            event,
        })
    });
    trigger.ok_or_else(|| invalid(vec![structure::without_trigger()]))
}

/// `400`, with what makes the graph unusable.
fn invalid(mut issues: Vec<Issue<'_>>) -> Failure {
    issues.truncate(MOST_LISTED);
    let why = json!({ "error": t("api.workflow_graph_invalid"), "issues": issues });
    Failure::Refused(StatusCode::BAD_REQUEST, why)
}
