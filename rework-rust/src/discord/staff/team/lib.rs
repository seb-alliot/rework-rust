//! The commands of the team of a server. Typed on its staff's own server, they are about the
//! community's. What the dashboard shares is in `guild_staff`.
mod resignation;

use discord_shared::module::{Command, CustomId, Module, SentForm};

/// As in the registry of the modules.
const STAFF_DIRECTORY: &str = "staff_directory";

pub static DIRECTORY: Module = Module {
    commands: &[Command::typed("demission", |call| {
        Box::pin(resignation::open_form(call))
    })],
    forms: &[SentForm::new(CustomId::Is(resignation::FORM), |call| {
        Box::pin(resignation::ask(call))
    })],
    ..Module::of(Some(STAFF_DIRECTORY))
};
