//! What the bot does by itself in the channels of a server: the threads it opens on the
//! messages, and the messages it keeps at the bottom; and the threads its members open and
//! manage from a panel. The rules the dashboard shares are in `guild_channels`.
mod auto_threads;
mod sticky_messages;
mod thread_panels;

use runique::prelude::DbErr;
use twilight_model::{
    channel::Message,
    gateway::{Intents, event::EventType},
};

use base_discord::Refusal;
use base_web::response::Failure;
use discord_shared::{
    failures::Failed,
    module::{Command, Component, CustomId, Listener, Module, SentForm, Task},
};

/// As in the registry of the modules.
const AUTO_THREAD: &str = "auto_thread";

const NEW_MESSAGES: &[EventType] = &[EventType::MessageCreate];
/// Without the second, Discord leaves the text of the messages empty.
const TO_READ_THEM: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

pub static MODULE: Module = Module {
    commands: &[Command::typed("thread", |call| {
        Box::pin(thread_panels::command::run(call))
    })],
    // The registry names none of them: `thread_panels` looks itself whether the module is on.
    components: &[
        Component::button(CustomId::StartsWith(thread_panels::OPEN), |call| {
            Box::pin(thread_panels::open(call))
        }),
        Component::button(CustomId::StartsWith(thread_panels::JOIN), |call| {
            Box::pin(thread_panels::ask_to_join(call))
        }),
        Component::button(CustomId::StartsWith(thread_panels::ANSWER), |call| {
            Box::pin(thread_panels::answer_request(call))
        }),
        Component::button(CustomId::Is(thread_panels::MANAGE), |call| {
            Box::pin(thread_panels::manage(call))
        }),
        Component::button(CustomId::Is(thread_panels::CLOSE), |call| {
            Box::pin(thread_panels::close(call))
        }),
        Component::button(CustomId::Is(thread_panels::RESOLVE), |call| {
            Box::pin(thread_panels::resolve(call))
        }),
        Component::button(CustomId::Is(thread_panels::CLAIM), |call| {
            Box::pin(thread_panels::claim(call))
        }),
        Component::menu(CustomId::Is(thread_panels::ACT), |call| {
            Box::pin(thread_panels::choose(call))
        }),
        Component::menu(CustomId::StartsWith(thread_panels::VALUES_OF), |call| {
            Box::pin(thread_panels::values_chosen(call))
        }),
        Component::menu(CustomId::StartsWith(thread_panels::MEMBERS_OF), |call| {
            Box::pin(thread_panels::members_chosen(call))
        }),
    ],
    forms: &[
        SentForm::new(CustomId::StartsWith(thread_panels::FORM), |call| {
            Box::pin(thread_panels::form_sent(call))
        }),
        SentForm::new(CustomId::StartsWith(thread_panels::TEXT_OF), |call| {
            Box::pin(thread_panels::text_sent(call))
        }),
    ],
    listeners: &[
        Listener::to(NEW_MESSAGES, TO_READ_THEM, |heard| {
            Box::pin(auto_threads::on_message(heard))
        }),
        Listener::to(NEW_MESSAGES, TO_READ_THEM, |heard| {
            Box::pin(sticky_messages::on_message(heard))
        }),
        Listener::to(NEW_MESSAGES, Intents::GUILD_MESSAGES, |heard| {
            Box::pin(thread_panels::on_message(heard))
        }),
    ],
    tasks: &[Task {
        name: "sticky-expiry",
        times: "* * * * *",
        run: |engine| Box::pin(sticky_messages::take_away_ended(engine)),
    }],
    ..Module::of(Some(AUTO_THREAD))
};

/// Whether the message answers a command or a button.
fn answers_interaction(message: &Message) -> bool {
    message.interaction_metadata.is_some()
}

/// What `guild_channels` couldn't do, for the logs: nobody asked for anything.
fn failed(failure: Failure) -> Failed {
    match failure {
        Failure::Db(error) => error.into(),
        Failure::Discord(error) => Refusal::from(error).into(),
        Failure::Refused(status, why) => DbErr::Custom(format!("{status} : {why}")).into(),
    }
}
