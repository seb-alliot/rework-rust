//! What the engine asks of Discord and of the database, for a run under way on a server.
use guild_workflows::{
    effects::{ActionCall, Done, Effects, Inputs, Outputs, Rankings, ServerInfo, VariableChange},
    kept::{cooldowns, variables},
    values::{ChannelValue, MemberValue, RoleValue},
};

use crate::{
    actions::{checks, members, places},
    reading,
};

pub use guild_workflows::effects::{Around, Refused};

/// The effects of a run that really happens.
pub struct Live<'a> {
    pub around: Around<'a>,
}

impl Effects for Live<'_> {
    fn role<'a>(&'a self, role_id: &'a str) -> Done<'a, Option<RoleValue>> {
        Box::pin(async move { Ok(reading::role(&self.around, role_id).await) })
    }

    fn channel<'a>(&'a self, channel_id: &'a str) -> Done<'a, Option<ChannelValue>> {
        Box::pin(async move { Ok(reading::channel(&self.around, channel_id).await) })
    }

    fn member<'a>(&'a self, user_id: &'a str) -> Done<'a, Option<MemberValue>> {
        Box::pin(async move { Ok(reading::member(&self.around, user_id).await) })
    }

    fn server(&self) -> Done<'_, ServerInfo> {
        Box::pin(async move { Ok(reading::server_info(&self.around).await?) })
    }

    fn risk<'a>(&'a self, user_id: &'a str) -> Done<'a, i64> {
        Box::pin(async move { Ok(reading::risk(&self.around, user_id).await) })
    }

    fn level<'a>(&'a self, user_id: &'a str) -> Done<'a, i64> {
        Box::pin(async move { Ok(reading::level(&self.around, user_id).await) })
    }

    fn rankings(&self) -> Done<'_, Rankings> {
        Box::pin(async move { Ok(reading::rankings(&self.around).await?) })
    }

    fn check_action<'a>(&'a self, kind: &'a str, inputs: &'a Inputs) -> Done<'a, ()> {
        Box::pin(checks::check(&self.around, kind, inputs))
    }

    fn run_action<'a>(&'a self, call: ActionCall<'a>) -> Done<'a, Outputs> {
        Box::pin(run(&self.around, call))
    }

    fn claim_cooldown<'a>(
        &'a self,
        node_id: &'a str,
        subject: &'a str,
        seconds: i64,
    ) -> Done<'a, bool> {
        let Around {
            engine,
            workflow_id,
            ..
        } = self.around;
        Box::pin(async move {
            // A cooldown belongs to an automation: without one, there is nothing to hold.
            if workflow_id.is_empty() {
                return Ok(true);
            }
            let db = &engine.db;
            Ok(cooldowns::claim(db, workflow_id, node_id, subject, seconds).await?)
        })
    }

    fn variable<'a>(&'a self, name: &'a str, subject: &'a str) -> Done<'a, f64> {
        let Around {
            engine, data_id, ..
        } = self.around;
        Box::pin(async move { Ok(variables::read(&engine.db, data_id, name, subject).await?) })
    }

    fn update_variable<'a>(
        &'a self,
        name: &'a str,
        subject: &'a str,
        change: VariableChange,
        amount: f64,
    ) -> Done<'a, f64> {
        let Around {
            engine, data_id, ..
        } = self.around;
        Box::pin(async move {
            let db = &engine.db;
            let worth = match change {
                VariableChange::Add => variables::add(db, data_id, name, subject, amount).await?,
                VariableChange::Set => variables::set(db, data_id, name, subject, amount).await?,
            };
            Ok(worth)
        })
    }
}

/// Checks first: an action that can't be done is refused before it changes anything.
async fn run(around: &Around<'_>, call: ActionCall<'_>) -> Result<Outputs, Refused> {
    checks::check(around, call.kind, call.inputs).await?;
    match call.kind {
        "SendMessage" | "SendEmbed" | "SendDM" | "ReplyToMessage" | "KeepMessage"
        | "SendLogMessage" | "DeleteMessage" | "PinMessage" | "AddReaction" | "LockChannel"
        | "UnlockChannel" | "SetSlowmode" | "RenameChannel" | "CreateThread" => {
            places::run(around, call).await
        }
        "AddRole" | "RemoveRole" | "AddTemporaryRole" | "SetNickname" | "TimeoutMember"
        | "KickMember" | "BanMember" | "CreateTicket" | "GiveCoins" | "RemoveCoins" | "GiveXp"
        | "AddMemberNote" => members::run(around, call).await,
        unknown => Err(Refused::of(unknown, "action inconnue")),
    }
}
