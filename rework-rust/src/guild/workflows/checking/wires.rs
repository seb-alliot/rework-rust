//! The wires of a graph: the ports they join, and those nothing comes in.
// Bot: packages/shared/src/workflow/validate.ts, `validateGraph`.
use runique::prelude::{HashMap, HashSet};

use super::{Issue, loops::Links};
use crate::graph::{
    Edge, Graph, Node,
    catalog::{self, Port, PortKind},
    ports::{inputs_of, outputs_of},
};

/// A port of a node.
type At<'a> = (&'a str, &'a str);

/// Where the wires that hold lead.
#[derive(Default)]
pub struct Wired<'a> {
    pub flow: Links<'a>,
    /// From who reads to what is read, as the values are looked for.
    pub data: Links<'a>,
}

/// The ports wires were seen at, and those with more than one.
#[derive(Default)]
struct Seen<'a> {
    ports: HashSet<At<'a>>,
    crowded: Vec<At<'a>>,
}

impl<'a> Seen<'a> {
    fn add(&mut self, port: At<'a>) {
        if !self.ports.insert(port) && !self.crowded.contains(&port) {
            self.crowded.push(port);
        }
    }
}

pub fn check<'a>(graph: &'a Graph, issues: &mut Vec<Issue<'a>>) -> Wired<'a> {
    let by_id: HashMap<&str, &Node> = graph
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();
    let mut wired = Wired::default();
    let (mut left, mut filled) = (Seen::default(), Seen::default());
    for edge in &graph.edges {
        let carried = match carried_by(edge, &by_id, graph) {
            Ok(Some(carried)) => carried,
            Ok(None) => continue,
            Err(issue) => {
                issues.push(issue.on_wire(&edge.id));
                continue;
            }
        };
        let (source, target) = (edge.source.as_str(), edge.target.as_str());
        if carried == PortKind::Exec {
            left.add((source, edge.source_handle.as_str()));
            wired.flow.entry(source).or_default().push(target);
        } else {
            filled.add((target, edge.target_handle.as_str()));
            wired.data.entry(target).or_default().push(source);
        }
    }
    // Nothing would say which of two nodes comes first.
    for (node_id, _) in left.crowded {
        let message = "Une sortie d'exécution ne peut être reliée qu'à un seul nœud.";
        issues.push(Issue::error("EXEC_FORK", message).on(node_id));
    }
    for (node_id, _) in &filled.crowded {
        let message = "Une entrée de données ne peut recevoir qu'un seul fil.";
        issues.push(Issue::error("DATA_MERGE", message).on(node_id));
    }
    for node in &graph.nodes {
        tell_missing(node, &filled.ports, issues);
    }
    wired
}

/// What goes through a wire; `None` at a node of an unknown kind, told already.
fn carried_by<'a>(
    edge: &Edge,
    by_id: &HashMap<&str, &Node>,
    graph: &Graph,
) -> Result<Option<PortKind>, Issue<'a>> {
    let ends = (
        by_id.get(edge.source.as_str()),
        by_id.get(edge.target.as_str()),
    );
    let (Some(source), Some(target)) = ends else {
        let message = "Un fil pointe vers un nœud inexistant.";
        return Err(Issue::error("DANGLING_EDGE", message));
    };
    if catalog::node(&source.kind).is_none() || catalog::node(&target.kind).is_none() {
        return Ok(None);
    }
    let from = kind_of(&outputs_of(source, graph), &edge.source_handle);
    let to = kind_of(&inputs_of(target), &edge.target_handle);
    let (Some(from), Some(to)) = (from, to) else {
        let message = format!(
            "Fil rattaché à un port inexistant ({} → {}).",
            edge.source_handle, edge.target_handle
        );
        return Err(Issue::error("UNKNOWN_PORT", message));
    };
    if !from.connects_to(to) {
        // The names of the kinds are those the catalog writes.
        let message = format!("Types incompatibles : {from:?} ne peut pas alimenter {to:?}.");
        return Err(Issue::error("TYPE_MISMATCH", message));
    }
    Ok(Some(from))
}

fn kind_of(ports: &[Port], id: &str) -> Option<PortKind> {
    let port = ports.iter().find(|port| port.id == id);
    port.map(|port| port.kind)
}

/// The inputs a node can't do without. A setting of the same name fills one too: `Delay`
/// works so.
fn tell_missing<'a>(node: &'a Node, filled: &HashSet<At<'_>>, issues: &mut Vec<Issue<'a>>) {
    let Some(known) = catalog::node(&node.kind) else {
        return;
    };
    for input in inputs_of(node) {
        if input.kind == PortKind::Exec || input.optional {
            continue;
        }
        let is_set = node.config.get(&input.id).is_some_and(|set| set != "");
        if !is_set && !filled.contains(&(node.id.as_str(), input.id.as_str())) {
            let message = format!(
                "L'entrée « {} » de {} n'est pas renseignée.",
                input.label, known.label
            );
            issues.push(Issue::error("MISSING_INPUT", message).on(&node.id));
        }
    }
}
