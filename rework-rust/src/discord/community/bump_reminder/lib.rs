//! The reminder to bump: the bot sees by itself that a server was just bumped, and says
//! so again once it can be. Nothing is set up.
mod bumps;
mod ping_choice;
mod providers;
mod reminders;

use discord_shared::module::{Command, Listener, Module, Task};
use twilight_model::gateway::{Intents, event::EventType};

const BUMP_REMINDER: &str = "bump_reminder";

pub static MODULE: Module = Module {
    commands: &[Command::typed("bump-ping", |call| {
        Box::pin(ping_choice::choose(call))
    })],
    listeners: &[Listener::to(
        &[EventType::MessageCreate],
        Intents::GUILD_MESSAGES,
        |heard| Box::pin(bumps::notice(heard)),
    )],
    tasks: &[Task {
        name: "bump-reminders",
        times: "* * * * *",
        run: |engine| Box::pin(reminders::send_due(engine)),
    }],
    ..Module::of(Some(BUMP_REMINDER))
};
