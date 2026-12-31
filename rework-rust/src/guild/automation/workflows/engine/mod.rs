//! Goes through a graph: what the wires carry is read on demand, the flow follows a stack
//! that can be kept, so that a wait in the middle of a loop outlives a restart.
pub mod dry_run;
mod flow;
mod info_nodes;
mod ports;
mod pure_nodes;
mod texts;

use std::time::Instant;

use runique::prelude::{
    HashMap,
    serde_json::{Map, Value},
};

use crate::{
    effects::{Effects, Inputs, Outputs, Refused},
    graph::Graph,
    state::{Frame, Outcome, State, Step, StepStatus},
};

/// Where a run starts from.
pub enum Start {
    /// What its trigger gives, by port.
    Trigger(Map<String, Value>),
    /// What was kept when it began to wait.
    Resumed(State),
}

pub struct Finished {
    pub outcome: Outcome,
    /// What has to be kept, for a run that waits.
    pub state: State,
    pub steps: Vec<Step>,
}

/// A run under way.
struct Run<'a> {
    graph: &'a Graph,
    effects: &'a dyn Effects,
    state: State,
    steps: Vec<Step>,
    /// What the data nodes gave, by node. Forgotten at each turn of a loop, or all of them
    /// would work on the first item, and once a variable is written.
    known: HashMap<&'a str, Outputs>,
    /// The ports being read, each one needed by the one before.
    resolving: Vec<(&'a str, &'a str)>,
    started: Instant,
}

/// Runs `graph` until it ends, fails or waits. Never fails itself: the outcome says it.
pub async fn run(graph: &Graph, effects: &dyn Effects, start: Start) -> Finished {
    let state = match start {
        Start::Resumed(state) => state,
        Start::Trigger(trigger_outputs) => {
            let mut state = State {
                trigger_outputs,
                ..State::default()
            };
            let Some(trigger) = graph.trigger() else {
                return Finished {
                    outcome: Outcome::Failed("Aucun déclencheur dans le graphe.".to_string()),
                    state,
                    steps: Vec::new(),
                };
            };
            if let Some(first) = graph.target_of(&trigger.id, "next") {
                state.stack.push(Frame::Node {
                    node_id: first.to_string(),
                });
            }
            state
        }
    };
    let mut run = Run {
        graph,
        effects,
        state,
        steps: Vec::new(),
        known: HashMap::new(),
        resolving: Vec::new(),
        started: Instant::now(),
    };
    let outcome = match run.follow().await {
        Ok(None) => Outcome::Completed,
        Ok(Some(resume_at)) => Outcome::Suspended { resume_at },
        Err(Refused(why)) => {
            run.blame_last_step(&why);
            Outcome::Failed(why)
        }
    };
    Finished {
        outcome,
        state: run.state,
        steps: run.steps,
    }
}

impl Run<'_> {
    /// An action that failed has its own step already; anything else is put on the last one.
    fn blame_last_step(&mut self, why: &str) {
        if let Some(last) = self.steps.last_mut()
            && last.status == StepStatus::Done
        {
            last.status = StepStatus::Failed;
            last.error = Some(why.to_string());
        }
    }
}

/// What comes in `port`, null when nothing does.
fn input<'i>(inputs: &'i Inputs, port: &str) -> &'i Value {
    inputs.get(port).unwrap_or(&Value::Null)
}

fn outputs<const COUNT: usize>(by_port: [(&str, Value); COUNT]) -> Outputs {
    let by_port = by_port.into_iter();
    by_port
        .map(|(port, value)| (port.to_string(), value))
        .collect()
}
