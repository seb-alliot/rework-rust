//! `/setup`: what is set on the server and what is missing, set from Discord when it can be
//! (`apps/bot/src/panels/setupPanel.ts`). The steps are those of the « Prise en main » page
//! (`guild_setup`).
mod changes;
mod panel;
mod security;
mod security_tools;

use discord_shared::module::{Command, Component, CustomId, Module};

/// `setup:home`, `setup:step:{key}`, `setup:open` for the menu whose value holds the key,
/// `setup:set:{key}` for the menus, `setup:act:{action}`, `setup:sec:{tool}`.
const PREFIX: &str = "setup:";

pub static MODULE: Module = Module {
    commands: &[Command::typed("setup", |call| Box::pin(panel::open(call)))],
    components: &[
        Component::button(CustomId::StartsWith(PREFIX), |call| {
            Box::pin(panel::answer(call))
        }),
        Component::menu(CustomId::StartsWith(PREFIX), |call| {
            Box::pin(panel::answer(call))
        }),
    ],
    ..Module::of(None)
};
