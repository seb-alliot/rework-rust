//! The prestige ranking on Discord: its commands, the points of the reactions, and what the
//! ranking needs at set times. Those of the messages and of the voice come with their XP,
//! in `discord_leveling`; all the rest is in `guild_prestige`.
mod commands;
mod reactions;

use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::{
    module::{Command, Listener, Module, Task},
    server::servers::is_served_here,
};
use guild_prestige::{event_announcements, upkeep};

/// Apart from the module, as in the registry: `/prestige-admin` is what turns it on, and
/// `/prestige global` shows the ranking of the other servers.
pub static COMMANDS: Module = Module {
    commands: &[
        Command::typed("prestige", |call| Box::pin(commands::member::run(call))),
        Command::typed("prestige-admin", |call| {
            Box::pin(commands::staff::run(call))
        })
        .completed_by(|call| Box::pin(commands::staff::suggest_tiers(call))),
    ],
    ..Module::of(None)
};

pub static MODULE: Module = Module {
    listeners: &[Listener::to(
        &[EventType::ReactionAdd],
        Intents::GUILD_MESSAGE_REACTIONS,
        |heard| Box::pin(reactions::reward(heard)),
    )],
    tasks: &[
        Task {
            name: "ranked-events",
            times: "4-59/5 * * * *",
            run: |engine| {
                Box::pin(async { Ok(event_announcements::move_on(engine, is_served_here).await?) })
            },
        },
        // After the busiest hours of Europe: who was active the evening before doesn't wake
        // up to a loss.
        Task {
            name: "ranked-decay",
            times: "10 4 * * *",
            run: |engine| {
                Box::pin(async {
                    Ok(upkeep::take_points_of_absent(&engine.db, is_served_here).await?)
                })
            },
        },
        Task {
            name: "ranked-streak-freezes",
            times: "10 0 * * 1",
            run: |engine| Box::pin(async { Ok(upkeep::give_streak_freezes(&engine.db).await?) }),
        },
        Task {
            name: "ranked-logs-prune",
            times: "40 3 * * *",
            run: |engine| Box::pin(async { Ok(upkeep::forget_old_movements(&engine.db).await?) }),
        },
    ],
    ..Module::of(Some("prestige"))
};
