//! The shape of a graph: its nodes, its trigger, and what its flow reaches. What is set in
//! the nodes is in `settings`, what links them in `wires`.
// Bot: packages/shared/src/workflow/validate.ts, `validateGraph` and `pausedModuleIssues`.
use runique::prelude::HashSet;

use super::{
    Issue,
    loops::{self, Links},
    settings, wires,
};
use crate::graph::{
    Graph, MOST_NODES, Node,
    catalog::{self, Category},
};
use guild_core::modules;

pub fn issues_of(graph: &Graph) -> Vec<Issue<'_>> {
    let nodes = &graph.nodes;
    if nodes.is_empty() {
        return vec![Issue::error("EMPTY_GRAPH", "Le workflow est vide.")];
    }
    let mut issues = Vec::new();
    if nodes.len() > MOST_NODES {
        let message = format!(
            "Le workflow dépasse la limite de {MOST_NODES} nœuds ({}).",
            nodes.len()
        );
        issues.push(Issue::error("TOO_MANY_NODES", message));
    }
    let ids: HashSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();
    if ids.len() != nodes.len() {
        let message = "Deux nœuds portent le même identifiant.";
        issues.push(Issue::error("DUPLICATE_NODE_ID", message));
    }
    for node in nodes {
        if catalog::node(&node.kind).is_none() {
            let message = format!("Type de nœud inconnu : {}.", node.kind);
            issues.push(Issue::error("UNKNOWN_NODE_TYPE", message).on(&node.id));
        }
    }
    let triggers: Vec<&Node> = nodes.iter().filter(|node| is_trigger(node)).collect();
    match triggers.as_slice() {
        [] => issues.push(without_trigger()),
        [_, second, ..] => {
            let message = "Un workflow ne peut avoir qu'un seul déclencheur.";
            issues.push(Issue::error("MULTIPLE_TRIGGERS", message).on(&second.id));
        }
        [_] => {}
    }

    let wired = wires::check(graph, &mut issues);
    settings::check(graph, &mut issues);
    if let Some(node_id) = loops::first_in_loop(nodes, &wired.flow) {
        let message = "Le flux d'exécution boucle sur lui-même. Utilisez un nœud « Pour chaque » pour répéter une action.";
        issues.push(Issue::error("EXEC_CYCLE", message).on(node_id));
    }
    if let Some(node_id) = loops::first_in_loop(nodes, &wired.data) {
        let message = "Deux nœuds de données dépendent l'un de l'autre.";
        issues.push(Issue::error("DATA_CYCLE", message).on(node_id));
    }
    if let [trigger] = triggers.as_slice() {
        tell_unreached(nodes, &trigger.id, &wired.flow, &mut issues);
    }
    issues
}

pub fn without_trigger() -> Issue<'static> {
    Issue::error("NO_TRIGGER", "Le workflow n'a aucun déclencheur.")
}

/// The nodes whose module is withdrawn from the product. Apart from the rest: an automation
/// already saved can still be opened and read, only a save refuses it.
pub fn paused_modules(graph: &Graph) -> impl Iterator<Item = Issue<'_>> {
    graph.nodes.iter().filter_map(|node| {
        let known = catalog::node(&node.kind)?;
        let module = modules::find(known.module.as_deref()?)?;
        (module.paused && !module.core).then(|| {
            let message = format!(
                "« {} » dépend d'un module en pause : il ne se déclenchera pas.",
                known.label
            );
            Issue::error("PAUSED_MODULE", message).on(&node.id)
        })
    })
}

fn is_trigger(node: &Node) -> bool {
    catalog::node(&node.kind).is_some_and(|known| known.category == Category::Trigger)
}

/// The nodes of the flow it never gets to. Those of data are read on demand.
fn tell_unreached<'a>(
    nodes: &'a [Node],
    trigger_id: &'a str,
    flow: &Links<'a>,
    issues: &mut Vec<Issue<'a>>,
) {
    let mut reached = HashSet::new();
    let mut next = vec![trigger_id];
    while let Some(id) = next.pop() {
        if reached.insert(id) {
            next.extend(flow.get(id).into_iter().flatten().copied());
        }
    }
    for node in nodes {
        let Some(known) = catalog::node(&node.kind) else {
            continue;
        };
        let is_in_flow = matches!(known.category, Category::Action | Category::Flow);
        if is_in_flow && !reached.contains(node.id.as_str()) {
            let message = format!(
                "« {} » n'est relié à aucun chemin d'exécution.",
                known.label
            );
            issues.push(Issue::warning("UNREACHABLE_NODE", message).on(&node.id));
        }
    }
}
