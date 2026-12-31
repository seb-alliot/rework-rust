//! The staff simulator: `/simulation` plays a scenario of fake incidents in the sandbox
//! channel, and a moderator in training answers each with the buttons under it. No sanction
//! is ever applied. The dashboard composes the scenarios (`guild_simulation`).
mod answers;
mod command;
mod incidents;
mod report;
mod scoring;
mod sessions;
mod steps;

use discord_shared::module::{Command, Component, CustomId, Module};

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("simulation", |call| Box::pin(command::run(call)))
            .completed_by(|call| Box::pin(command::complete(call))),
    ],
    components: &[Component::button(
        CustomId::StartsWith(incidents::BUTTON),
        |call| Box::pin(answers::press(call)),
    )],
    ..Module::of(None)
};
