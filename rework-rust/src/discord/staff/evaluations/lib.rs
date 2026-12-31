//! How the staff is doing: `/evaluations`. What the dashboard shares is in
//! `guild_staff::evaluation`.
mod asked;
mod command;
mod shown;

use discord_shared::module::{Command, Module, Requested};

pub static MODULE: Module = Module {
    commands: &[Command::typed("evaluations", |call| {
        Box::pin(command::run(call))
    })],
    // The assistants of the MCP server ask by these names.
    requests: &[
        Requested {
            name: "evaluation_make",
            run: |request| Box::pin(asked::make(request)),
        },
        Requested {
            name: "evaluation_note",
            run: |request| Box::pin(asked::add_note(request)),
        },
    ],
    ..Module::of(Some("evaluations"))
};
