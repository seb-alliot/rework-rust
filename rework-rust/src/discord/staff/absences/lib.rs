//! The absences of the staff: `/absent`, the buttons the superior decides with, and the
//! notice to whoever mentions someone away. What the dashboard shares is in `guild_absences`.
mod asked;
mod command;
mod decision;
mod declaring;
mod ending;
mod mentions;

use discord_shared::module::{Command, Component, CustomId, Listener, Module, Requested, SentForm};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    commands: &[Command::typed("absent", |call| {
        Box::pin(command::run(call))
    })],
    components: &[Component::button(
        CustomId::StartsWith(decision::BUTTON),
        |call| Box::pin(decision::decide(call)),
    )],
    forms: &[SentForm::new(
        CustomId::StartsWith(declaring::FORM),
        |call| Box::pin(declaring::confirm(call)),
    )],
    listeners: &[Listener::to(
        &[EventType::MessageCreate],
        Intents::GUILD_MESSAGES,
        |heard| Box::pin(mentions::on_message(heard)),
    )],
    // The assistants of the MCP server ask by these names.
    requests: &[
        Requested {
            name: "absence_declare",
            run: |request| Box::pin(asked::declare_one(request)),
        },
        Requested {
            name: "absence_decide",
            run: |request| Box::pin(asked::decide(request)),
        },
        Requested {
            name: "absence_erase",
            run: |request| Box::pin(asked::remove(request)),
        },
    ],
    ..Module::of(Some("absences"))
};
