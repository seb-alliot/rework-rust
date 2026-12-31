//! All a run does outside its graph: the engine knows Discord and the database only through
//! here, so that a trial reads without ever writing.
use std::fmt;

use runique::{
    chrono_tz::Tz,
    prelude::{
        AEngine, BoxFuture, DbErr,
        serde_json::{Map, Value},
    },
};

use crate::values::{ChannelValue, MemberValue, RoleValue};
use base_discord::{Refusal, server_content::server::Server};

/// Where a run is under way. In a network `here` and `data_id` differ: the members, the
/// channels and the roles are those of `here`, the automations are kept under `data_id`.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub engine: &'a AEngine,
    /// The server where it happened.
    pub here: &'a str,
    /// The server whose data `here` uses.
    pub data_id: &'a str,
    /// Empty for a graph being tried or checked, never saved.
    pub workflow_id: &'a str,
    /// `here`, as Discord describes it.
    pub server: &'a Server,
}

/// The values given to a node, by port.
pub type Inputs = Map<String, Value>;
pub type Outputs = Map<String, Value>;

/// Why something couldn't be done, in the words kept with the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub String);

impl Refused {
    pub fn of(action: &str, why: impl fmt::Display) -> Self {
        Self(format!("{action} : {why}"))
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

impl From<DbErr> for Refused {
    fn from(error: DbErr) -> Self {
        Self(error.to_string())
    }
}

impl From<Refusal> for Refused {
    fn from(refusal: Refusal) -> Self {
        Self(refusal.in_full())
    }
}

pub type Done<'a, T> = BoxFuture<'a, Result<T, Refused>>;

/// An action to run, with what comes in its ports and its settings.
#[derive(Clone, Copy)]
pub struct ActionCall<'a> {
    /// The kind of the node: `SendMessage`…
    pub kind: &'a str,
    pub inputs: &'a Inputs,
    pub config: &'a Map<String, Value>,
    /// What an action remembers from one run to the next is kept under it.
    pub node_id: &'a str,
}

/// What a graph reads of its server.
#[derive(Clone, Debug)]
pub struct ServerInfo {
    pub name: String,
    pub member_count: i64,
    pub zone: Tz,
}

/// The first three members of each ranking, as text.
#[derive(Clone, Debug, Default)]
pub struct Rankings {
    pub messages_of_month: String,
    pub voice_of_month: String,
    pub thanks_of_month: String,
    pub xp: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariableChange {
    Add,
    Set,
}

/// What has a body here is what a trial does unless it says otherwise.
pub trait Effects: Send + Sync {
    /// `None` when there is no such role any more; the same for the next two.
    fn role<'a>(&'a self, role_id: &'a str) -> Done<'a, Option<RoleValue>>;

    fn channel<'a>(&'a self, channel_id: &'a str) -> Done<'a, Option<ChannelValue>>;

    fn member<'a>(&'a self, user_id: &'a str) -> Done<'a, Option<MemberValue>>;

    fn server(&self) -> Done<'_, ServerInfo>;

    fn run_action<'a>(&'a self, call: ActionCall<'a>) -> Done<'a, Outputs>;

    /// From 0 to 100.
    fn risk<'a>(&'a self, _user_id: &'a str) -> Done<'a, i64> {
        Box::pin(async { Ok(0) })
    }

    fn level<'a>(&'a self, _user_id: &'a str) -> Done<'a, i64> {
        Box::pin(async { Ok(0) })
    }

    fn rankings(&self) -> Done<'_, Rankings> {
        Box::pin(async { Ok(Rankings::default()) })
    }

    /// Fails as the action would, without doing anything: the module off, a right missing, a
    /// role or a member out of reach.
    fn check_action<'a>(&'a self, _kind: &'a str, _inputs: &'a Inputs) -> Done<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    /// Whether the cooldown was over: it then starts again, for `seconds`.
    fn claim_cooldown<'a>(
        &'a self,
        _node_id: &'a str,
        _subject: &'a str,
        _seconds: i64,
    ) -> Done<'a, bool> {
        Box::pin(async { Ok(true) })
    }

    /// A variable of the member `subject`, or of the server when it is empty.
    fn variable<'a>(&'a self, _name: &'a str, _subject: &'a str) -> Done<'a, f64> {
        Box::pin(async { Ok(0.0) })
    }

    /// Gives what the variable is worth from then on.
    fn update_variable<'a>(
        &'a self,
        _name: &'a str,
        _subject: &'a str,
        _change: VariableChange,
        amount: f64,
    ) -> Done<'a, f64> {
        Box::pin(async move { Ok(amount) })
    }
}
