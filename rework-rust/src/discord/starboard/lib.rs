//! The starboard on Discord: the votes under the messages and their copies, the votes the
//! bot starts, the messages deleted, and `/starlight`. What the dashboard shares is in
//! `guild_starboard`.
mod command;
mod messages;
mod reactions;
mod recounts;
mod threads;

use discord_shared::module::{Command, Listener, Module};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    commands: &[Command::typed("starlight", |call| {
        Box::pin(command::starlight(call))
    })],
    listeners: &[
        Listener::to(
            &[
                EventType::ReactionAdd,
                EventType::ReactionRemove,
                EventType::ReactionRemoveEmoji,
                EventType::ReactionRemoveAll,
            ],
            Intents::GUILD_MESSAGE_REACTIONS,
            |heard| Box::pin(reactions::follow(heard)),
        ),
        Listener::to(
            &[EventType::MessageCreate],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(messages::start_votes(heard)),
        ),
        Listener::to(
            &[EventType::MessageDelete, EventType::MessageDeleteBulk],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(messages::follow_deletion(heard)),
        ),
    ],
    ..Module::of(Some("starboard"))
};
