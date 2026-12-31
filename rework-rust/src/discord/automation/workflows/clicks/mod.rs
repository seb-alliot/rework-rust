//! The buttons and the menus under the messages the automations send.
pub mod button;
pub mod menu;
mod once;

use runique::prelude::{serde_json::Value, *};

use base_database::data_server::data_server;
use entities_automations::workflow::{Column, Entity};
use guild_workflows::graph::{Graph, Node};

/// The node that sent what is used, one of these `kinds`. Read again each time: changing the
/// automation changes what the messages already sent answer. `None` when it is gone, or of
/// another server.
async fn sender_of(
    engine: &AEngine,
    guild_id: &str,
    (workflow_id, node_id): (&str, &str),
    kinds: &[&str],
) -> Result<Option<Node>, DbErr> {
    let db = &engine.db;
    let found: Option<(String, Value)> = search!(Entity => Id eq workflow_id)
        .into_select()
        .select_only()
        .columns([Column::GuildId, Column::Graph])
        .into_tuple()
        .one(db)
        .await?;
    let Some((owner, graph)) = found else {
        return Ok(None);
    };
    // In a network, the automations are kept under the main server.
    if owner != guild_id && owner != data_server(db, guild_id).await {
        return Ok(None);
    }
    let nodes = Graph::of(&graph).map(|graph| graph.nodes);
    let mut nodes = nodes.unwrap_or_default().into_iter();
    Ok(nodes.find(|node| node.id == node_id && kinds.contains(&node.kind.as_str())))
}
