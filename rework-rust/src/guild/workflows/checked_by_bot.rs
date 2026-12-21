//! What the bot says of a workflow's graph. The catalog of the nodes and the
//! engine that runs them are the bot's: it judges a graph, this server saves
//! it. Nothing the bot answers opens a right or reaches the database as it is.
use runique::{prelude::*, translation::t};
use serde_json::{Value, json};

use crate::{bot::internal, common::response::Failure};

/// Checking asks Discord about the author and the channels of the graph.
const LONGEST_WAIT: Duration = Duration::from_secs(20);
/// Longer than any name of the catalog: nothing else is kept as a trigger.
const LONGEST_TRIGGER: usize = 100;
const MOST_LISTED: usize = 500;

/// What triggers a workflow, kept beside its graph to find in one request the
/// workflows an event concerns.
pub struct Trigger {
    pub kind: String,
    pub event: String,
}

/// A graph the bot accepts.
pub struct Accepted {
    pub trigger: Trigger,
    /// What the bot won't be able to do as things are: said, not refused.
    pub warnings: Vec<Value>,
}

#[derive(Deserialize)]
struct Checked {
    refusal: Option<String>,
    #[serde(default)]
    issues: Vec<Value>,
    trigger: Option<SentTrigger>,
    #[serde(default)]
    warnings: Vec<Value>,
}

#[derive(Deserialize)]
struct SentTrigger {
    #[serde(rename = "triggerType")]
    kind: String,
    #[serde(rename = "triggerEvent")]
    event: String,
}

#[derive(Deserialize)]
struct Validated {
    issues: Vec<Value>,
}

/// What is wrong in `graph`, for the editor: nothing is saved.
pub async fn issues_of(graph: &Value) -> Result<Vec<Value>, Failure> {
    let sent = json!({ "graph": graph });
    let validated: Validated = internal::ask("workflows/validate", &sent, LONGEST_WAIT)
        .await
        .map_err(unavailable)?;
    Ok(listed(validated.issues))
}

/// Checks `graph` before it is saved on the server. `author` is the member who
/// isn't an administrator: a workflow acts with the bot's rights, so they can't
/// put in it a role above theirs, nor a sanction they couldn't apply.
pub async fn accepted(
    guild_id: &str,
    graph: &Value,
    author: Option<&str>,
) -> Result<Accepted, Failure> {
    let sent = json!({ "guildId": guild_id, "graph": graph, "actorUserId": author });
    let checked: Checked = internal::ask("workflows/check", &sent, LONGEST_WAIT)
        .await
        .map_err(unavailable)?;
    if let Some(refusal) = checked.refusal.filter(|refusal| !refusal.is_empty()) {
        return Err(Failure::refused(StatusCode::FORBIDDEN, &refusal));
    }
    if !checked.issues.is_empty() {
        return Err(invalid(listed(checked.issues)));
    }
    // An answer without issues always names the trigger: anything else isn't
    // the bot's answer, and nothing is saved from it.
    let trigger = checked
        .trigger
        .filter(|trigger| is_name(&trigger.kind) && is_name(&trigger.event))
        .ok_or_else(|| unavailable("no trigger in the bot's answer".to_string()))?;
    Ok(Accepted {
        trigger: Trigger {
            kind: trigger.kind,
            event: trigger.event,
        },
        warnings: listed(checked.warnings),
    })
}

/// `400`, with what makes the graph unusable.
pub fn invalid(issues: Vec<Value>) -> Failure {
    let why = json!({ "error": t("api.workflow_graph_invalid"), "issues": issues });
    Failure::Refused(StatusCode::BAD_REQUEST, why)
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.len() <= LONGEST_TRIGGER
}

/// Only objects, and not more than a page can show.
fn listed(mut values: Vec<Value>) -> Vec<Value> {
    values.retain(Value::is_object);
    values.truncate(MOST_LISTED);
    values
}

/// The graph can't be judged without the bot: nothing is saved unchecked.
fn unavailable(why: String) -> Failure {
    tracing::warn!(why, "vérification du workflow impossible");
    Failure::refused(
        StatusCode::SERVICE_UNAVAILABLE,
        &t("api.workflow_check_unavailable"),
    )
}
