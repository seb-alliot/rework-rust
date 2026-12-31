//! What being active on a server gives: XP and levels, prestige points and coins, for each
//! message and each minute in voice; the periods when XP is boosted; the cards and the
//! rankings that show it.
mod boosts;
mod commands;
pub mod gains;

pub use commands::{drawn_curve, standing::Standing};

use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::module::{Command, Listener, Module, Task};
use guild_progression::levels::xp::LEVELING;

/// The messages, with their text: a long one may give more.
const WRITTEN: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("rank", |call| Box::pin(commands::rank::run(call))),
        Command::typed("leveling", |call| Box::pin(commands::staff::run(call))),
        Command::typed("leaderboard", |call| {
            Box::pin(commands::leaderboard::run(call))
        }),
        Command::typed("top", |call| Box::pin(commands::top::run(call))),
    ],
    listeners: &[Listener::to(
        &[EventType::MessageCreate],
        WRITTEN,
        |heard| Box::pin(gains::written::on_message(heard)),
    )],
    tasks: &[
        // The TypeScript bot has a timer for it, not a planned task. Who is in voice is
        // told by `discord_shared::voices::voice`, whose events the statistics ask for.
        Task {
            name: "voice-xp",
            times: "* * * * *",
            run: |engine| Box::pin(gains::voice::count_everywhere(engine)),
        },
        Task {
            name: "xp-boosts",
            times: "* * * * *",
            run: |engine| Box::pin(boosts::announcements::send_due(engine)),
        },
    ],
    ..Module::of(Some(LEVELING))
};
