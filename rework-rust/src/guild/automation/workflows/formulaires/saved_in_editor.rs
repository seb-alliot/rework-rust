//! What the editor of the page saves: the same rules as `POST /workflows` and
//! `PUT /workflows/{workflow_id}`, which it goes through.
use runique::{
    axum::body::to_bytes,
    prelude::{
        serde_json::{Value, from_slice},
        *,
    },
};

use crate::{
    WorkflowInPath,
    workflow_writes::{change, create},
};
use base_web::{request::JsonBody, response::Failure};
use guild_core::access::{InGuild, Own};

/// The answer holds the graph that was sent, read whole.
const LARGEST_ANSWER: usize = 32 * 1024 * 1024;

/// A step the bot won't be able to do as things are.
#[derive(Serialize, Deserialize)]
pub struct Warning {
    #[serde(rename(deserialize = "nodeId"), default)]
    pub node_id: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Deserialize)]
pub struct SavedInEditor {
    pub workflow: SavedWorkflow,
    pub warnings: Vec<Warning>,
}

#[derive(Deserialize)]
pub struct SavedWorkflow {
    pub id: String,
}

/// Saves `automation` in the workflow `workflow_id`, or in a new one without it.
pub async fn save_in_editor(
    engine: &AEngine,
    member: &InGuild,
    workflow_id: Option<String>,
    automation: Value,
) -> Result<SavedInEditor, Failure> {
    let engine = Extension(engine.clone());
    let (member, body) = (Own(member.clone()), JsonBody(automation));
    // Large futures, kept off the stack of the page.
    let answer = match workflow_id {
        Some(workflow_id) => {
            let path = Path(WorkflowInPath { workflow_id });
            Box::pin(change(engine, member, path, body)).await?
        }
        None => Box::pin(create(engine, member, body)).await?,
    };
    let answer = to_bytes(answer.into_body(), LARGEST_ANSWER)
        .await
        .unwrap_or_default();
    Ok(from_slice(&answer)?)
}
