//! A run told of just before its first action: cut halfway by a stop of the bot, it leaves a
//! row whose lease ends, and which is then closed as interrupted. One whose conditions stop
//! it before any action costs nothing more.
// Bot: the row was only written once the run was over. A stop meanwhile left actions done,
// and nothing that said so.
use runique::{
    prelude::{serde_json::Value, tracing},
    tokio::sync::OnceCell,
};

use super::recorded::{self, Recorded};
use crate::effects::Live;
use guild_workflows::{
    effects::{ActionCall, Done, Effects, Inputs, Outputs, Rankings, ServerInfo, VariableChange},
    state::State,
    values::{ChannelValue, MemberValue, RoleValue},
};

pub struct Followed<'a> {
    live: Live<'a>,
    payload: &'a Value,
    /// Where the run starts from.
    begun: State,
    /// Its row, `None` within when it couldn't be written.
    execution_id: OnceCell<Option<String>>,
}

impl<'a> Followed<'a> {
    pub fn new(live: Live<'a>, payload: &'a Value, begun: State) -> Self {
        Self {
            live,
            payload,
            begun,
            execution_id: OnceCell::new(),
        }
    }

    /// Its row, when it went as far as an action.
    pub fn execution_id(&self) -> Option<&str> {
        self.execution_id.get()?.as_deref()
    }

    /// A row that can't be written stops nothing: the run is written at its end anyway.
    async fn tell_begun(&self) {
        let writing = self.execution_id.get_or_init(|| async {
            let around = self.live.around;
            let run = Recorded {
                here: around.here,
                data_id: around.data_id,
                workflow_id: around.workflow_id,
                payload: self.payload,
                execution_id: None,
                is_resumed: false,
            };
            let opened = recorded::open(&around.engine.db, run, &self.begun).await;
            opened
                .inspect_err(|error| {
                    let workflow = around.workflow_id;
                    tracing::warn!(%error, workflow, "début d'une automatisation non écrit");
                })
                .ok()
        });
        writing.await;
    }
}

impl Effects for Followed<'_> {
    fn role<'a>(&'a self, role_id: &'a str) -> Done<'a, Option<RoleValue>> {
        self.live.role(role_id)
    }

    fn channel<'a>(&'a self, channel_id: &'a str) -> Done<'a, Option<ChannelValue>> {
        self.live.channel(channel_id)
    }

    fn member<'a>(&'a self, user_id: &'a str) -> Done<'a, Option<MemberValue>> {
        self.live.member(user_id)
    }

    fn server(&self) -> Done<'_, ServerInfo> {
        self.live.server()
    }

    fn risk<'a>(&'a self, user_id: &'a str) -> Done<'a, i64> {
        self.live.risk(user_id)
    }

    fn level<'a>(&'a self, user_id: &'a str) -> Done<'a, i64> {
        self.live.level(user_id)
    }

    fn rankings(&self) -> Done<'_, Rankings> {
        self.live.rankings()
    }

    fn check_action<'a>(&'a self, kind: &'a str, inputs: &'a Inputs) -> Done<'a, ()> {
        self.live.check_action(kind, inputs)
    }

    fn run_action<'a>(&'a self, call: ActionCall<'a>) -> Done<'a, Outputs> {
        Box::pin(async move {
            self.tell_begun().await;
            self.live.run_action(call).await
        })
    }

    fn claim_cooldown<'a>(
        &'a self,
        node_id: &'a str,
        subject: &'a str,
        seconds: i64,
    ) -> Done<'a, bool> {
        self.live.claim_cooldown(node_id, subject, seconds)
    }

    fn variable<'a>(&'a self, name: &'a str, subject: &'a str) -> Done<'a, f64> {
        self.live.variable(name, subject)
    }

    fn update_variable<'a>(
        &'a self,
        name: &'a str,
        subject: &'a str,
        change: VariableChange,
        amount: f64,
    ) -> Done<'a, f64> {
        Box::pin(async move {
            self.tell_begun().await;
            self.live
                .update_variable(name, subject, change, amount)
                .await
        })
    }
}
