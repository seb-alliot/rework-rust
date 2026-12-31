//! The channels and the roles chosen in the editor itself: the only ones known before a run,
//! which gets the others from its trigger.
// Bot: workflow/staticChecks.ts.
use crate::graph::Graph;

#[derive(Clone, Copy)]
pub enum Chosen<'a> {
    Channel(&'a str),
    Role(&'a str),
}

/// What is wired so to the node `node_id`, by port. The last wire counts, as in the bot.
pub fn wired_to<'a>(graph: &'a Graph, node_id: &str) -> Vec<(&'a str, Chosen<'a>)> {
    let mut found: Vec<(&str, Chosen<'_>)> = Vec::new();
    for edge in graph.edges.iter().filter(|edge| edge.target == node_id) {
        let Some(source) = graph.node(&edge.source) else {
            continue;
        };
        let id = |key: &str| source.setting(key).as_str().filter(|id| !id.is_empty());
        let chosen = match source.kind.as_str() {
            "SelectChannel" => id("channelId").map(Chosen::Channel),
            "SelectRole" => id("roleId").map(Chosen::Role),
            _ => None,
        };
        let Some(chosen) = chosen else {
            continue;
        };
        let port = edge.target_handle.as_str();
        match found.iter_mut().find(|(known, _)| *known == port) {
            Some((_, kept)) => *kept = chosen,
            None => found.push((port, chosen)),
        }
    }
    found
}
