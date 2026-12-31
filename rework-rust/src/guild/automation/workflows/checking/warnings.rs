//! What the bot won't be able to do, told as soon as a workflow is saved: a module off, a
//! right missing in a chosen channel, a role out of its reach, a channel or a role removed.
//! Never a refusal: the right may be given afterwards, the module turned on.
// Bot: workflowService.ts, `collectSaveWarnings`.
use runique::prelude::{AEngine, Serialize, tracing};

use super::{
    actions,
    chosen::{Chosen, wired_to},
    found,
};
use crate::{
    effects::{Around, Inputs},
    graph::{
        Graph, Node,
        catalog::{self, Category, NodeDef},
    },
    values::written,
};
use base_discord::server_content::server;
use guild_core::access::InGuild;

/// A step the bot can't do as things are.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepWarning {
    node_id: String,
    message: String,
}

/// None for a server the bot isn't in, or when Discord doesn't answer: the graph is saved
/// all the same.
pub async fn of(
    engine: &AEngine,
    member: &InGuild,
    data_id: &str,
    graph: &Graph,
) -> Vec<StepWarning> {
    let here = member.guild_id.as_str();
    let server = match server::server(here).await {
        Ok(server) => server,
        Err(error) => {
            tracing::warn!(%error, here, "automatisation enregistrée sans vérification");
            return Vec::new();
        }
    };
    let Some(server) = &*server else {
        return Vec::new();
    };
    let around = Around {
        engine,
        here,
        data_id,
        workflow_id: "",
        server,
    };
    let mut warnings = Vec::new();
    for node in &graph.nodes {
        let known = catalog::node(&node.kind);
        if let Some(known) = known.filter(|known| known.category == Category::Action) {
            let messages = of_action(&around, graph, node, known).await;
            warnings.extend(messages.into_iter().map(|message| StepWarning {
                node_id: node.id.clone(),
                message,
            }));
        }
    }
    warnings
}

async fn of_action(
    around: &Around<'_>,
    graph: &Graph,
    node: &Node,
    known: &NodeDef,
) -> Vec<String> {
    let mut inputs = Inputs::new();
    let mut gone = Vec::new();
    for (port, chosen) in wired_to(graph, &node.id) {
        let (value, what) = match chosen {
            Chosen::Channel(id) => {
                let channel = found::channel(around, id).await;
                (channel.as_ref().map(written), "le salon choisi")
            }
            Chosen::Role(id) => {
                let role = found::role(around, id).await;
                (role.as_ref().map(written), "le rôle choisi")
            }
        };
        match value {
            Some(value) => {
                inputs.insert(port.to_string(), value);
            }
            None => gone.push(format!("{} : {what} n'existe plus", known.label)),
        }
    }
    if gone.is_empty() {
        let refused = actions::check_ahead(around, &node.kind, &inputs).await;
        gone.extend(refused.map(|refused| refused.0));
    }
    gone
}
