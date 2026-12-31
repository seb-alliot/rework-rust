//! From an interaction to the module that answers it, with what is common to all: what
//! may refuse, what is counted, what is told when it fails.
use std::{ops::Deref, time::Instant};

use runique::prelude::*;
use twilight_model::{
    application::interaction::{Interaction, InteractionData, InteractionType},
    channel::message::component::ComponentType,
};

use super::modules::{MODULES, one_of};
use base_discord::requests::messages::Message;
use base_redis::shared_with_bot::forget_server_at_once;
use discord_shared::{
    checks::{failures::Failed, refusals},
    module::{Command, Component, Module, Place, Run, SentForm},
    sending::calls::{Call, CommandCall, ComponentCall, FormCall},
    server::counts::{self, Gesture},
};

/// What answers, of what the modules declare.
#[derive(Clone, Copy)]
enum Handler {
    Command(&'static Command),
    Completion(Run<CommandCall>),
    Component(&'static Component),
    Form(&'static SentForm),
}

/// Who answers the interaction; `None` for what isn't written in Rust.
fn handler_of(interaction: &Interaction) -> Option<(&'static Module, Handler)> {
    match interaction.data.as_ref()? {
        InteractionData::ApplicationCommand(asked) => {
            let place = Place::of(asked.kind)?;
            let (module, command) = one_of(
                |module| module.commands,
                |command| command.place == place && command.name == asked.name,
            )?;
            let handler = match interaction.kind {
                InteractionType::ApplicationCommandAutocomplete => {
                    Handler::Completion(command.complete?)
                }
                _ => Handler::Command(command),
            };
            Some((module, handler))
        }
        InteractionData::MessageComponent(used) => {
            let is_menu = is_menu(used.component_type);
            let (module, component) = one_of(
                |module| module.components,
                |component| component.is_menu == is_menu && component.id.is_of(&used.custom_id),
            )?;
            Some((module, Handler::Component(component)))
        }
        InteractionData::ModalSubmit(sent) => {
            let (module, form) =
                one_of(|module| module.forms, |form| form.id.is_of(&sent.custom_id))?;
            Some((module, Handler::Form(form)))
        }
        _ => None,
    }
}

/// Anything else a member acts on in a message is a button, the entries of an overflow
/// menu included.
fn is_menu(kind: ComponentType) -> bool {
    matches!(
        kind,
        ComponentType::TextSelectMenu
            | ComponentType::UserSelectMenu
            | ComponentType::RoleSelectMenu
            | ComponentType::MentionableSelectMenu
            | ComponentType::ChannelSelectMenu
    )
}

/// Answers the interaction, when what it asks for is written in Rust.
pub async fn answer(engine: AEngine, interaction: Interaction) {
    let started = Instant::now();
    let Some((module, handler)) = handler_of(&interaction) else {
        return;
    };
    let Some((call, asked, message)) = Call::read(engine, interaction).await else {
        return;
    };
    if call.is_served_elsewhere() {
        return;
    }
    match (handler, asked) {
        (Handler::Command(command), InteractionData::ApplicationCommand(asked)) => {
            run_command(module, command, &CommandCall::new(call, *asked), started).await;
        }
        (Handler::Completion(complete), InteractionData::ApplicationCommand(asked)) => {
            let call = CommandCall::new(call, *asked);
            if let Err(failure) = suggest(module, complete, &call).await {
                tracing::warn!(command = call.command.name, %failure, "suggestions en échec");
            }
        }
        (Handler::Component(component), InteractionData::MessageComponent(used)) => {
            let call = ComponentCall::new(call, *used, message);
            run_component(&call.custom_id, component.run, &call).await;
        }
        (Handler::Form(form), InteractionData::ModalSubmit(sent)) => {
            let call = FormCall::new(call, *sent, message);
            run_component(&call.custom_id, form.run, &call).await;
        }
        _ => {}
    }
}

async fn run_command(module: &Module, command: &Command, call: &CommandCall, started: Instant) {
    let is_typed = command.place == Place::Typed;
    let (mut has_run, mut is_done) = (false, false);
    let work = async {
        if is_typed && let Some(refusal) = refusals::of_the_server(call).await? {
            return call.answer_privately(&Message::text(refusal)).await;
        }
        has_run = true;
        (command.run)(call).await?;
        is_done = true;
        Ok(())
    };
    let asked = Asked {
        module: module.key,
        counted_as: Some(module.key.unwrap_or(counts::NO_MODULE)),
        gesture: Gesture::Command,
        origin: format!("/{}", command.name),
    };
    let has_not_failed = serve(call, &asked, work).await;
    let took = started.elapsed();
    if module.hides_who_uses_it {
        return;
    }
    if is_typed {
        counts::count_command(call, took, has_not_failed);
        if is_done {
            counts::count_use(call);
        }
    }
    // After the answer: the member waits for it, not for the journal.
    if has_run {
        counts::note(call).await;
    }
}

/// Runs what a button, a menu or a form does.
async fn run_component<C: Deref<Target = Call>>(custom_id: &str, run: Run<C>, call: &C) {
    let module = module_stopping(custom_id);
    let asked = Asked {
        module,
        counted_as: module,
        gesture: Gesture::Component,
        origin: custom_id.split(':').take(2).collect::<Vec<_>>().join(":"),
    };
    let mut is_done = false;
    let work = async {
        run(call).await?;
        is_done = true;
        Ok::<(), Failed>(())
    };
    serve(call, &asked, work).await;
    if is_done && let Some(guild_id) = &call.guild_id {
        forget_server_at_once(&call.engine, guild_id).await;
    }
}

/// The module a component stops with, by the longest prefix registered for it.
fn module_stopping(custom_id: &str) -> Option<&'static str> {
    let prefixes = MODULES.iter().flat_map(|module| {
        let own = module.registered_prefixes.iter();
        let own = own.map(move |prefix| (*prefix, module.key));
        let of_others = module.prefixes_of_others.iter();
        own.chain(of_others.map(|(prefix, key)| (*prefix, Some(*key))))
    });
    let of_this = prefixes.filter(|(prefix, _)| custom_id.starts_with(prefix));
    of_this.max_by_key(|(prefix, _)| prefix.len())?.1
}

/// Whether nothing may tell who uses the module `key`.
fn hides_who_uses(key: Option<&str>) -> bool {
    let is_it = |module: &&Module| module.key == key && module.hides_who_uses_it;
    key.is_some() && MODULES.iter().any(is_it)
}

/// What is asked, for all that isn't the answer itself.
struct Asked {
    /// Whose stop on the server refuses it.
    module: Option<&'static str>,
    counted_as: Option<&'static str>,
    gesture: Gesture,
    /// What a failure is told under.
    origin: String,
}

/// Does the `work` unless the bot or the server refuses it, counts it, and tells its
/// member what failed. `false` when it failed: neither a refusal nor a member who left
/// is a failure.
async fn serve(call: &Call, asked: &Asked, work: impl Future<Output = Result<(), Failed>>) -> bool {
    let outcome = match is_refused(call, asked.module).await {
        Ok(true) => Ok(()),
        Ok(false) => {
            let is_shown = !hides_who_uses(asked.module);
            let started = Instant::now();
            let outcome = work.await;
            if let Some(module) = asked.counted_as {
                let is_done = outcome.as_ref().err().is_none_or(Failed::is_expired);
                let use_of_it = counts::Use {
                    gesture: asked.gesture,
                    took: started.elapsed(),
                    is_done,
                    is_shown,
                };
                counts::count_module(call, module, &use_of_it);
            }
            outcome
        }
        Err(failure) => Err(failure),
    };
    let Err(failure) = outcome else {
        return true;
    };
    // Next to the hour, what was used would point to who reported something.
    let origin = match asked.module {
        module if hides_who_uses(module) => "privé",
        _ => asked.origin.as_str(),
    };
    if failure.is_expired() {
        tracing::warn!(origin, "interaction expirée");
        return true;
    }
    tracing::error!(origin, %failure, "interaction en échec");
    if let Err(error) = call.tell_failure(&failure).await {
        tracing::warn!(origin, %error, "échec non annoncé");
    }
    false
}

/// Whether something keeps the bot from answering; its member is then told what.
async fn is_refused(call: &Call, module: Option<&str>) -> Result<bool, Failed> {
    let mut refusal = refusals::of_the_bot(call).await?;
    if refusal.is_none() {
        counts::count_gesture(call);
        refusal = refusals::of_the_module(call, module).await?;
    }
    if refusal.is_none() {
        refusal = refusals::of_progression(call, module).await;
    }
    let Some(refusal) = refusal else {
        return Ok(false);
    };
    call.answer_privately(&Message::text(refusal)).await?;
    Ok(true)
}

/// Completes the option being typed. There is no room there to tell a refusal: nothing
/// is suggested.
async fn suggest(
    module: &Module,
    complete: Run<CommandCall>,
    call: &CommandCall,
) -> Result<(), Failed> {
    if refusals::of_the_bot(call).await?.is_some() {
        return Ok(());
    }
    counts::count_gesture(call);
    if refusals::of_the_module(call, module.key).await?.is_some()
        || refusals::of_progression(call, module.key).await.is_some()
    {
        return call.suggest(&[]).await;
    }
    complete(call).await
}
