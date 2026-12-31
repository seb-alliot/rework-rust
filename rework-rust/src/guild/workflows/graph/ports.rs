//! The ports a node really has, once its settings and its wires are known. The engine and
//! the checks go through here, never through the ports of its kind.
use super::{
    Graph, Node,
    catalog::{self, Port, PortKind},
};
use base_writing::format::strings_in;

/// Only `FormatText` adds some: one by place left in its text.
pub fn inputs_of(node: &Node) -> Vec<Port> {
    let Some(known) = catalog::node(&node.kind) else {
        return Vec::new();
    };
    let mut ports = known.inputs.clone();
    if node.kind == "FormatText" {
        let places = node.setting("slots").as_array().into_iter().flatten();
        ports.extend(places.filter_map(|place| {
            let id = place["id"].as_str()?;
            let label = place["label"].as_str().filter(|label| !label.is_empty());
            Some(one(id.to_string(), label.unwrap_or(id), PortKind::String))
        }));
    }
    ports
}

/// `Switch` has one by case, and `ForEach` gives what its list holds.
pub fn outputs_of(node: &Node, graph: &Graph) -> Vec<Port> {
    let Some(known) = catalog::node(&node.kind) else {
        return Vec::new();
    };
    let mut ports = known.outputs.clone();
    match node.kind.as_str() {
        "Switch" => {
            ports.retain(|port| port.kind != PortKind::Exec);
            let cases = cases_of(node).enumerate();
            ports.extend(cases.map(|(at, case)| one(format!("case-{at}"), case, PortKind::Exec)));
            ports.push(one("default".to_string(), "Sinon", PortKind::Exec));
        }
        "ForEach" => {
            let held = held_by_list(node, graph);
            for port in ports.iter_mut().filter(|port| port.id == "item") {
                port.kind = held;
            }
        }
        _ => {}
    }
    ports
}

/// The cases of a `Switch`: the flow goes out of `case-<rank>`, or of `default`.
pub fn cases_of(node: &Node) -> impl Iterator<Item = &str> {
    strings_in(node.setting("cases")).filter(|case| !case.is_empty())
}

fn one(id: String, label: &str, kind: PortKind) -> Port {
    Port {
        id,
        label: label.to_string(),
        kind,
        item_type: None,
        optional: false,
    }
}

/// Read at the other end of the wire: without it, the roles of a member would come out as
/// text, and none could be removed.
fn held_by_list(node: &Node, graph: &Graph) -> PortKind {
    let source = graph.edge_into(&node.id, "list").and_then(|wire| {
        let known = catalog::node(&graph.node(&wire.source)?.kind)?;
        let mut ports = known.outputs.iter();
        ports.find(|port| port.id == wire.source_handle)
    });
    source
        .and_then(|port| port.item_type)
        .unwrap_or(PortKind::String)
}
