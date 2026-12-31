//! The channels with too many messages or too few: `/channelhealth`, what the bot suggests
//! or does about them every night, and what it tells the staff of them every week. The rules
//! the dashboard shares are in `guild_channels::health`.
mod asked;
mod command;
mod digest;
mod nightly;
mod shown;

use discord_shared::module::{Command, Module, Requested, Task};

pub static MODULE: Module = Module {
    commands: &[Command::typed("channelhealth", |call| {
        Box::pin(command::run(call))
    })],
    // Only goes on at four in the morning in Paris.
    tasks: &[Task {
        name: "channel-health-analysis",
        times: "0 * * * *",
        run: |engine| Box::pin(nightly::judge_everywhere(engine)),
    }],
    // The assistants of the MCP server ask by these names.
    requests: &[
        Requested {
            name: "channel_health_analyse",
            run: |request| Box::pin(asked::analyse(request)),
        },
        Requested {
            name: "channel_health_configure",
            run: |request| Box::pin(asked::configure(request)),
        },
        Requested {
            name: "channel_health_settle",
            run: |request| Box::pin(asked::settle_alert(request)),
        },
        Requested {
            name: "channel_health_split",
            run: |request| Box::pin(asked::split_channel(request)),
        },
        Requested {
            name: "channel_health_archive",
            run: |request| Box::pin(asked::archive(request)),
        },
    ],
    ..Module::of(Some("channel_health"))
};
