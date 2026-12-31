//! The flow: one node after the other, taken from a stack.
use std::time::Instant;

use runique::{
    chrono::TimeDelta,
    prelude::{NaiveDateTime, serde_json::Value},
};

use super::{Run, input, outputs};
use crate::{
    effects::{ActionCall, Inputs, Outputs, Refused, VariableChange},
    graph::{
        DEEPEST_LOOPS, LONGEST_RUN_MS, MOST_TURNS, MOST_VISITS, Node,
        catalog::{
            self, Category, CooldownScope, LONGEST_COOLDOWN_SECONDS, LONGEST_DELAY_SECONDS,
            variable_name,
        },
        ports::cases_of,
    },
    state::{Frame, Step, StepStatus, Turn},
    values::{as_bool, as_list, as_number, as_text, number},
};
use base_database::db::now;

/// How long a cooldown lasts without its setting.
const USUAL_COOLDOWN_SECONDS: f64 = 3600.0;
const USUAL_DELAY_SECONDS: f64 = 60.0;

/// A node the flow is at.
struct Visit<'a> {
    node: &'a Node,
    inputs: Inputs,
    started: Instant,
}

impl<'a> Run<'a> {
    /// Goes on until nothing is left, or gives when to go on again.
    pub(super) async fn follow(&mut self) -> Result<Option<NaiveDateTime>, Refused> {
        while !self.state.stack.is_empty() {
            self.check_budget()?;
            let resume_at = match self.state.stack.pop() {
                Some(Frame::Loop {
                    node_id,
                    items,
                    index,
                }) => {
                    self.turn(node_id, items, index);
                    None
                }
                Some(Frame::Node { node_id }) => self.visit(&node_id).await?,
                None => None,
            };
            if resume_at.is_some() {
                return Ok(resume_at);
            }
        }
        Ok(None)
    }

    fn check_budget(&self) -> Result<(), Refused> {
        let why = if self.state.node_visits > MOST_VISITS {
            format!("plus de {MOST_VISITS} nœuds parcourus")
        } else if self.state.iterations > MOST_TURNS {
            format!("plus de {MOST_TURNS} itérations")
        } else if self.started.elapsed().as_millis() > u128::from(LONGEST_RUN_MS.unsigned_abs()) {
            format!("exécution de plus de {LONGEST_RUN_MS} ms")
        } else {
            return Ok(());
        };
        Err(Refused(format!("Budget dépassé : {why}.")))
    }

    fn go_to(&mut self, node_id: &str, handle: &str) {
        if let Some(target) = self.graph.target_of(node_id, handle) {
            self.state.stack.push(Frame::Node {
                node_id: target.to_string(),
            });
        }
    }

    /// The next item of a loop, or what comes after it.
    fn turn(&mut self, node_id: String, items: Vec<Value>, index: usize) {
        self.known.clear();
        let Some(item) = items.get(index).cloned() else {
            self.state.loop_values.remove(&node_id);
            self.go_to(&node_id, "done");
            return;
        };
        self.state.iterations += 1;
        let turn = Turn { item, index };
        self.state.loop_values.insert(node_id.clone(), turn);
        // What follows the item is stacked first: its own nodes run before.
        self.state.stack.push(Frame::Loop {
            node_id: node_id.clone(),
            items,
            index: index + 1,
        });
        self.go_to(&node_id, "body");
    }

    async fn visit(&mut self, node_id: &str) -> Result<Option<NaiveDateTime>, Refused> {
        let Some(node) = self.graph.node(node_id) else {
            return Ok(None);
        };
        let known = catalog::node(&node.kind)
            .ok_or_else(|| Refused(format!("Type de nœud inconnu : {}.", node.kind)))?;
        self.state.node_visits += 1;
        let started = Instant::now();
        let visit = Visit {
            node,
            inputs: self.inputs(node).await?,
            started,
        };
        match node.kind.as_str() {
            "If" => {
                let (handle, branch) = if as_bool(input(&visit.inputs, "condition")) {
                    ("true", "Vrai")
                } else {
                    ("false", "Faux")
                };
                self.go_to(&node.id, handle);
                self.tell(visit, outputs([("branche", branch.into())]));
            }
            "Switch" => self.switch(visit),
            "Cooldown" => self.cooldown(visit).await?,
            "ForEach" => self.enter_loop(visit)?,
            "Delay" => return Ok(Some(self.wait(visit))),
            _ if known.category == Category::Action => self.act(visit).await?,
            // The flow has nothing to do in a data node.
            _ => self.note(visit, StepStatus::Skipped, Outputs::new(), None),
        }
        Ok(None)
    }

    fn switch(&mut self, visit: Visit<'_>) {
        let node = visit.node;
        let value = as_text(input(&visit.inputs, "value"));
        // Ranked as its ports are, the empty cases aside.
        let (handle, way_out) = match cases_of(node).position(|case| case == value) {
            Some(rank) => (format!("case-{rank}"), value),
            None => ("default".to_string(), "Sinon".to_string()),
        };
        self.go_to(&node.id, &handle);
        self.tell(visit, outputs([("sortie", way_out.into())]));
    }

    async fn cooldown(&mut self, visit: Visit<'_>) -> Result<(), Refused> {
        let node = visit.node;
        let set = number_or(node.setting("seconds"), USUAL_COOLDOWN_SECONDS);
        let seconds = set.clamp(1.0, LONGEST_COOLDOWN_SECONDS as f64) as i64;
        let subject = self.cooldown_subject(CooldownScope::of(node.setting("scope")));
        let is_free = self
            .effects
            .claim_cooldown(&node.id, &subject, seconds)
            .await?;
        self.go_to(&node.id, if is_free { "next" } else { "blocked" });
        self.tell(visit, outputs([("disponible", is_free.into())]));
        Ok(())
    }

    /// Whom a cooldown holds back, empty for the whole server.
    fn cooldown_subject(&self, scope: CooldownScope) -> String {
        let of_trigger = scope.output().and_then(|output| {
            let id = self
                .state
                .trigger_outputs
                .get(output)?
                .get("id")?
                .as_str()?;
            Some(format!("{output}:{id}"))
        });
        of_trigger.unwrap_or_default()
    }

    fn enter_loop(&mut self, visit: Visit<'_>) -> Result<(), Refused> {
        let items = as_list(input(&visit.inputs, "list"));
        let count = items.len();
        if count > MOST_TURNS.unsigned_abs() as usize {
            return Err(Refused(format!(
                "La liste parcourue contient {count} éléments, au-delà de la limite de {MOST_TURNS}."
            )));
        }
        let stack = self.state.stack.iter();
        let around = stack.filter(|frame| matches!(frame, Frame::Loop { .. }));
        if around.count() >= DEEPEST_LOOPS {
            return Err(Refused(format!(
                "Imbrication de boucles supérieure à {DEEPEST_LOOPS}."
            )));
        }
        self.state.stack.push(Frame::Loop {
            node_id: visit.node.id.clone(),
            items,
            index: 0,
        });
        self.tell(visit, outputs([("éléments", count.into())]));
        Ok(())
    }

    /// The run goes on at the next node: the wait itself is over by then.
    fn wait(&mut self, visit: Visit<'_>) -> NaiveDateTime {
        let node = visit.node;
        let seconds = match input(&visit.inputs, "seconds") {
            Value::Null => number_or(node.setting("seconds"), USUAL_DELAY_SECONDS),
            sent => as_number(sent),
        };
        let seconds = seconds.clamp(1.0, LONGEST_DELAY_SECONDS as f64);
        self.go_to(&node.id, "next");
        self.tell(visit, outputs([("secondes", number(seconds))]));
        now() + TimeDelta::milliseconds((seconds * 1000.0) as i64)
    }

    async fn act(&mut self, visit: Visit<'a>) -> Result<(), Refused> {
        let node = visit.node;
        let given = match self.run_action(node, &visit.inputs).await {
            Ok(given) => given,
            Err(refused) => {
                let why = Some(refused.0.clone());
                self.note(visit, StepStatus::Failed, Outputs::new(), why);
                return Err(refused);
            }
        };
        let kept = given.clone();
        self.state.action_outputs.insert(node.id.clone(), kept);
        self.tell(visit, given);
        self.go_to(&node.id, "next");
        Ok(())
    }

    async fn run_action(&mut self, node: &'a Node, inputs: &Inputs) -> Result<Outputs, Refused> {
        let change = match node.kind.as_str() {
            "AddToVariable" => VariableChange::Add,
            "SetVariable" => VariableChange::Set,
            kind => {
                let call = ActionCall {
                    kind,
                    inputs,
                    config: &node.config,
                    node_id: &node.id,
                };
                return self.effects.run_action(call).await;
            }
        };
        let name = variable_name(node.setting("name"));
        if name.is_empty() {
            let why = "Le nom de la variable n'est pas renseigné.";
            return Err(Refused(why.to_string()));
        }
        let subject = self.variable_subject(node).await?;
        let amount = as_number(input(inputs, "amount"));
        let effects = self.effects;
        let worth = effects
            .update_variable(&name, &subject, change, amount)
            .await?;
        // What was read before no longer holds.
        self.known.clear();
        Ok(outputs([("value", number(worth))]))
    }

    fn tell(&mut self, visit: Visit<'_>, given: Outputs) {
        self.note(visit, StepStatus::Done, given, None);
    }

    fn note(
        &mut self,
        visit: Visit<'_>,
        status: StepStatus,
        given: Outputs,
        error: Option<String>,
    ) {
        let lasted = visit.started.elapsed().as_millis();
        self.steps.push(Step {
            order: self.state.step_order,
            node_id: visit.node.id.clone(),
            node_type: visit.node.kind.clone(),
            status,
            inputs: visit.inputs,
            outputs: given,
            error,
            duration_ms: i32::try_from(lasted).unwrap_or(i32::MAX),
        });
        self.state.step_order += 1;
    }
}

/// `usual` when nothing is set.
fn number_or(set: &Value, usual: f64) -> f64 {
    if set.is_null() { usual } else { as_number(set) }
}
