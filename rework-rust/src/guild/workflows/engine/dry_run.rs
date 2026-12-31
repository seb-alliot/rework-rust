//! Tries a graph: the server is read for real, but no action leaves, no cooldown starts and
//! no variable is written: what one would be worth is only remembered, for the conditions that
//! read it later. Each action is told with what it would have received.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::prelude::{HashMap, serde_json::Value};
use serde::{Deserialize, Serialize};

use super::{Finished, Start};
use crate::{
    effects::{
        ActionCall, Done, Effects, Inputs, Outputs, Rankings, Refused, ServerInfo, VariableChange,
    },
    engine,
    graph::{
        Graph,
        catalog::{self, Port, PortKind},
    },
    state::Outcome,
    values::{ChannelValue, MemberValue, MessageValue, RoleValue, written},
};

/// The most waits a trial goes past.
const MOST_WAITS: usize = 20;

/// What the event and the actions give in a trial.
pub struct Sample {
    pub member: Option<MemberValue>,
    pub channel: Option<ChannelValue>,
    pub role: Option<RoleValue>,
    pub message: Option<MessageValue>,
}

impl Sample {
    fn of(&self, kind: PortKind) -> Value {
        match kind {
            PortKind::Member => written(&self.member),
            PortKind::Channel => written(&self.channel),
            PortKind::Role => written(&self.role),
            PortKind::Message => written(&self.message),
            PortKind::String => "Exemple".into(),
            PortKind::Number => 1.into(),
            PortKind::Boolean => true.into(),
            PortKind::List => Value::Array(Vec::new()),
            PortKind::Exec | PortKind::Guild => Value::Null,
        }
    }

    fn in_ports(&self, ports: &[Port]) -> Outputs {
        let data = ports.iter().filter(|port| port.kind != PortKind::Exec);
        data.map(|port| (port.id.clone(), self.of(port.kind)))
            .collect()
    }
}

/// What a node of this kind gives in a trial: a value of its type in each port, which only
/// has to feed the steps. Nothing for an unknown kind.
pub fn sample_outputs(kind: &str, sample: &Sample) -> Outputs {
    catalog::node(kind)
        .map(|known| sample.in_ports(&known.outputs))
        .unwrap_or_default()
}

/// The event a trial runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Sample,
    /// What started the last run.
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan<'a> {
    pub member_id: &'a str,
    pub source: Source,
    /// Whether the member was chosen, not taken for want of another.
    pub is_chosen: bool,
}

/// Who plays the member, and on which event: `user_id` tries the graph. The last run has its
/// own member, so that one who is `chosen` needs a sample.
pub fn plan<'a>(user_id: &'a str, chosen: Option<&'a str>, source: Source) -> Plan<'a> {
    match chosen.filter(|member_id| !member_id.is_empty()) {
        Some(member_id) => Plan {
            member_id,
            source: Source::Sample,
            is_chosen: true,
        },
        None => Plan {
            member_id: user_id,
            source,
            is_chosen: false,
        },
    }
}

/// Goes through `graph` from one end to the other, and gives all its steps: a wait is told,
/// then the trial goes on at once where the run would later.
pub async fn run(
    graph: &Graph,
    real: &dyn Effects,
    sample: &Sample,
    trigger_outputs: Outputs,
) -> Finished {
    let trial = Trial {
        real,
        sample,
        kept: Mutex::default(),
    };
    let mut finished = engine::run(graph, &trial, Start::Trigger(trigger_outputs)).await;
    for _ in 0..MOST_WAITS {
        if !matches!(finished.outcome, Outcome::Suspended { .. }) {
            break;
        }
        let mut steps = finished.steps;
        let next = engine::run(graph, &trial, Start::Resumed(finished.state)).await;
        steps.extend(next.steps);
        finished = Finished {
            outcome: next.outcome,
            state: next.state,
            steps,
        };
    }
    finished
}

/// Reads as `real` does, and only tells what it would do.
struct Trial<'a> {
    real: &'a dyn Effects,
    sample: &'a Sample,
    /// What the variables would be worth by now, by name and subject.
    kept: Mutex<HashMap<(String, String), f64>>,
}

impl Trial<'_> {
    fn kept(&self) -> MutexGuard<'_, HashMap<(String, String), f64>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Effects for Trial<'_> {
    fn role<'a>(&'a self, role_id: &'a str) -> Done<'a, Option<RoleValue>> {
        self.real.role(role_id)
    }

    fn channel<'a>(&'a self, channel_id: &'a str) -> Done<'a, Option<ChannelValue>> {
        self.real.channel(channel_id)
    }

    fn member<'a>(&'a self, user_id: &'a str) -> Done<'a, Option<MemberValue>> {
        self.real.member(user_id)
    }

    fn server(&self) -> Done<'_, ServerInfo> {
        self.real.server()
    }

    fn risk<'a>(&'a self, user_id: &'a str) -> Done<'a, i64> {
        self.real.risk(user_id)
    }

    fn level<'a>(&'a self, user_id: &'a str) -> Done<'a, i64> {
        self.real.level(user_id)
    }

    fn rankings(&self) -> Done<'_, Rankings> {
        self.real.rankings()
    }

    fn check_action<'a>(&'a self, kind: &'a str, inputs: &'a Inputs) -> Done<'a, ()> {
        self.real.check_action(kind, inputs)
    }

    /// Fails where the real one would: a member gone, a role removed, a right missing.
    fn run_action<'a>(&'a self, call: ActionCall<'a>) -> Done<'a, Outputs> {
        Box::pin(async move {
            let Some(known) = catalog::node(call.kind) else {
                return Ok(Outputs::new());
            };
            let mut needed = known.inputs.iter().filter(|port| is_needed(port));
            let empty = needed.find(|port| call.inputs.get(&port.id).is_none_or(Value::is_null));
            if let Some(port) = empty {
                return Err(Refused(format!(
                    "« {} » est vide : {} échouerait.",
                    port.label, known.label
                )));
            }
            self.real.check_action(call.kind, call.inputs).await?;
            Ok(self.sample.in_ports(&known.outputs))
        })
    }

    fn variable<'a>(&'a self, name: &'a str, subject: &'a str) -> Done<'a, f64> {
        let key = (name.to_string(), subject.to_string());
        let known = self.kept().get(&key).copied();
        match known {
            Some(worth) => Box::pin(async move { Ok(worth) }),
            None => self.real.variable(name, subject),
        }
    }

    /// What it would be worth, kept for the next steps.
    // Bot: forgotten at once, so that a condition on it took the other branch.
    fn update_variable<'a>(
        &'a self,
        name: &'a str,
        subject: &'a str,
        change: VariableChange,
        amount: f64,
    ) -> Done<'a, f64> {
        Box::pin(async move {
            let worth = match change {
                VariableChange::Set => amount,
                VariableChange::Add => self.variable(name, subject).await? + amount,
            };
            let key = (name.to_string(), subject.to_string());
            self.kept().insert(key, worth);
            Ok(worth)
        })
    }
}

/// Whether an action fails without anything in `port`.
fn is_needed(port: &Port) -> bool {
    let is_entity = matches!(
        port.kind,
        PortKind::Member | PortKind::Role | PortKind::Channel | PortKind::Message
    );
    is_entity && !port.optional
}
