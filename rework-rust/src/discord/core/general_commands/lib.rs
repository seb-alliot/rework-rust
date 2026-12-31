//! The commands that belong to no module.
mod ping;

use discord_shared::module::{Command, Module};

pub static MODULE: Module = Module {
    commands: &[Command::typed("ping", |call| Box::pin(ping::ping(call)))],
    ..Module::of(None)
};
