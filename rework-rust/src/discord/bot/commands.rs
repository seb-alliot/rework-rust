//! From an interaction to the command that answers it.
use std::time::Instant;

use runique::prelude::*;
use twilight_model::application::interaction::{Interaction, InteractionData};

use base_discord::requests::messages::Message;
use discord_general_commands::ping;
use discord_shared::{command_call::CommandCall, counts, failures::Failed, owner, refusals};

/// A command written in Rust.
struct Command {
    name: &'static str,
    /// The module it stops with.
    module: Option<&'static str>,
}

const COMMANDS: [Command; 1] = [Command {
    name: "ping",
    module: None,
}];

/// Whether `name` can be taken over: a command (`/ping`) or a module.
pub fn is_known(name: &str) -> bool {
    COMMANDS
        .iter()
        .any(|command| name.strip_prefix('/') == Some(command.name) || Some(name) == command.module)
}

async fn run(command: &Command, call: &CommandCall) -> Result<(), Failed> {
    match command.name {
        "ping" => ping(call).await,
        name => {
            tracing::error!(name, "commande sans traitement");
            Ok(())
        }
    }
}

/// Answers the interaction when it is a command this bot took over.
pub async fn answer(engine: AEngine, interaction: Interaction) {
    let Some(InteractionData::ApplicationCommand(asked)) = &interaction.data else {
        return;
    };
    let Some(command) = COMMANDS.iter().find(|known| known.name == asked.name) else {
        return;
    };
    if !owner::is_ours(&engine, command.name, command.module).await {
        return;
    }
    let (id, started) = (interaction.id.to_string(), Instant::now());
    let Some(call) = CommandCall::read(engine, interaction).await else {
        return;
    };
    // Another bot serves this server: one of its own, or a white label.
    let instance = call
        .settings
        .as_ref()
        .and_then(|row| row.instance_id.as_ref());
    if instance.is_some() || !owner::claim(&call.engine, &id).await {
        return;
    }

    let outcome = match is_refused(command, &call).await {
        Ok(true) => return,
        Ok(false) => run_and_count(command, &call, started).await,
        Err(failure) => Err(failure),
    };
    if let Err(failure) = outcome {
        tell(command, &call, &failure).await;
    }
}

/// Whether something keeps the command from running; its member is then told what.
async fn is_refused(command: &Command, call: &CommandCall) -> Result<bool, Failed> {
    let mut refusal = refusals::of_the_bot(call).await?;
    if refusal.is_none() {
        counts::count_gesture(call);
        refusal = refusals::of_the_module(call, command.module).await?;
    }
    if refusal.is_none() {
        refusal = refusals::of_the_server(call).await?;
    }
    let Some(refusal) = refusal else {
        return Ok(false);
    };
    call.answer_privately(&Message::text(refusal)).await?;
    Ok(true)
}

async fn run_and_count(
    command: &Command,
    call: &CommandCall,
    started: Instant,
) -> Result<(), Failed> {
    let outcome = run(command, call).await;
    let took = started.elapsed();
    // After the answer: the member waits for it, not for the journal.
    counts::note(call).await;
    if outcome.is_ok() {
        counts::count_use(call);
    }
    counts::count_run(call, command.module, took, outcome.is_ok());
    outcome
}

async fn tell(command: &Command, call: &CommandCall, failure: &Failed) {
    if failure.is_expired() {
        tracing::warn!(command = command.name, "interaction expirée");
        return;
    }
    tracing::error!(command = command.name, %failure, "commande en échec");
    if let Err(error) = call.tell_failure(failure).await {
        tracing::warn!(command = command.name, %error, "échec non annoncé");
    }
}
