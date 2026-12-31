//! The nicknames a server refuses, replaced on arrival, at each change, or all at once with
//! `/rescan`, whose two other searches are about the young accounts and the messages of the
//! past. The settings and the banned words are in `guild_automod`.
mod changes;
mod command;
mod replacing;
mod rules;
mod scan;

use discord_shared::module::{Command, Listener, Module, Requested};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    commands: &[Command::typed("rescan", |call| {
        Box::pin(command::run(call))
    })],
    listeners: &[
        Listener::to(&[EventType::MemberAdd], Intents::GUILD_MEMBERS, |heard| {
            Box::pin(changes::on_arrival(heard))
        }),
        Listener::to(
            &[EventType::MemberUpdate],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(changes::on_change(heard)),
        ),
    ],
    // The assistants of the MCP server ask by this name.
    requests: &[Requested {
        name: "nicknames_scan",
        run: |request| Box::pin(scan::asked(request)),
    }],
    ..Module::of(Some("nickname_moderation"))
};
