//! What goes in and out of the nodes, read on demand: a data node nothing useful is wired to
//! is never read.
use runique::prelude::serde_json::Value;

use super::{Run, info_nodes, outputs, pure_nodes};
use crate::{
    effects::{Done, Inputs, Outputs, Refused},
    graph::{
        Node,
        catalog::{self, Category, PortKind, variable_name},
        ports::inputs_of,
    },
    state::RUN_INFO,
    values::{MemberValue, as_text, number},
};

impl<'a> Run<'a> {
    /// All that comes in `node`, the flow aside.
    pub(super) async fn inputs(&mut self, node: &'a Node) -> Result<Inputs, Refused> {
        let mut inputs = Inputs::new();
        for port in inputs_of(node) {
            if port.kind == PortKind::Exec {
                continue;
            }
            let value = self.input(node, &port.id, port.kind).await?;
            inputs.insert(port.id, value);
        }
        Ok(inputs)
    }

    /// What its wire carries, else its setting of the same name.
    async fn input(
        &mut self,
        node: &'a Node,
        port: &str,
        kind: PortKind,
    ) -> Result<Value, Refused> {
        let Some(wire) = self.graph.edge_into(&node.id, port) else {
            return Ok(node.setting(port).clone());
        };
        let value = self.read(&wire.source, &wire.source_handle).await?;
        Ok(if kind == PortKind::String && !value.is_string() {
            Value::String(as_text(&value))
        } else {
            value
        })
    }

    /// Whose variable `node` reads or writes: the member wired to it, else the server, empty.
    /// A member wired but gone is an error: the variable of the server isn't theirs.
    pub(super) async fn variable_subject(&mut self, node: &'a Node) -> Result<String, Refused> {
        if self.graph.edge_into(&node.id, "member").is_none() {
            return Ok(String::new());
        }
        let member = self.input(node, "member", PortKind::Member).await?;
        let member = MemberValue::read(&member).ok_or_else(|| {
            let why = "Membre absent : la variable du membre ne peut pas être lue ni écrite.";
            Refused(why.to_string())
        })?;
        Ok(member.id)
    }

    /// What comes out of `port`. Boxed, since it reads what comes in the node, and so on up
    /// the wires.
    fn read<'r>(&'r mut self, node_id: &'a str, port: &'a str) -> Done<'r, Value> {
        Box::pin(async move {
            if self.resolving.contains(&(node_id, port)) {
                let why = format!("Dépendance circulaire sur {node_id}.{port}.");
                return Err(Refused(why));
            }
            self.resolving.push((node_id, port));
            let value = self.value_out(node_id, port).await?;
            self.resolving.pop();
            Ok(value.unwrap_or_default())
        })
    }

    async fn value_out(&mut self, node_id: &'a str, port: &str) -> Result<Option<Value>, Refused> {
        let Some(node) = self.graph.node(node_id) else {
            return Ok(None);
        };
        let Some(known) = catalog::node(&node.kind) else {
            return Ok(None);
        };
        let state = &self.state;
        Ok(match (known.category, node.kind.as_str()) {
            (Category::Trigger, _) => state.trigger_outputs.get(port).cloned(),
            // Those of the last time it ran.
            (Category::Action, _) => {
                let given = state.action_outputs.get(node_id);
                given.and_then(|given| given.get(port)).cloned()
            }
            // Counted when the run started.
            (_, "RunInfo") => {
                let counted = state.trigger_outputs.get(RUN_INFO);
                let count = counted.and_then(|counted| counted.get(port));
                let count = count.filter(|count| count.is_number()).cloned();
                Some(count.unwrap_or_else(|| Value::from(0)))
            }
            (_, "ForEach") => {
                let turn = state.loop_values.get(node_id);
                match port {
                    "item" => turn.map(|turn| turn.item.clone()),
                    "index" => Some(Value::from(turn.map_or(0, |turn| turn.index))),
                    _ => None,
                }
            }
            _ => {
                if let Some(given) = self.known.get(node_id) {
                    given.get(port).cloned()
                } else {
                    let given = self.compute(node).await?;
                    let value = given.get(port).cloned();
                    self.known.insert(node_id, given);
                    value
                }
            }
        })
    }

    /// All a data node gives.
    async fn compute(&mut self, node: &'a Node) -> Result<Outputs, Refused> {
        if node.kind == "GetVariable" {
            let name = variable_name(node.setting("name"));
            let subject = self.variable_subject(node).await?;
            let worth = if name.is_empty() {
                0.0
            } else {
                self.effects.variable(&name, &subject).await?
            };
            return Ok(outputs([("value", number(worth))]));
        }
        let inputs = self.inputs(node).await?;
        match info_nodes::read(node, &inputs, self.effects).await? {
            Some(given) => Ok(given),
            None => Ok(pure_nodes::compute(node, &inputs)),
        }
    }
}
