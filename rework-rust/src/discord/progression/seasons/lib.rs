//! The seasons the experience is ranked over: `/seasons`, and what opens, closes and is said
//! by itself when a date comes. The rules the dashboard shares are in
//! `guild_leveling::ranked_seasons`.
mod asked;
mod command;
mod due;

use discord_shared::module::{Command, Module, Requested, Task};

/// As in the registry of the modules.
const SEASONS: &str = "seasons";

pub static MODULE: Module = Module {
    commands: &[Command::typed("seasons", |call| {
        Box::pin(command::run(call))
    })],
    tasks: &[Task {
        name: "season-check",
        times: "0 * * * *",
        run: |engine| Box::pin(due::see_to(engine)),
    }],
    // The assistants of the MCP server ask by these names.
    requests: &[
        Requested {
            name: "season_plan",
            run: |request| Box::pin(asked::plan_one(request)),
        },
        Requested {
            name: "season_change",
            run: |request| Box::pin(asked::change(request)),
        },
        Requested {
            name: "season_erase",
            run: |request| Box::pin(asked::remove(request)),
        },
        Requested {
            name: "season_open",
            run: |request| Box::pin(asked::start(request)),
        },
        Requested {
            name: "season_close",
            run: |request| Box::pin(asked::end(request)),
        },
        Requested {
            name: "season_rewards",
            run: |request| Box::pin(asked::give_again(request)),
        },
    ],
    ..Module::of(Some(SEASONS))
};
