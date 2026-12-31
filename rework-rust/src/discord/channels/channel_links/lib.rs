//! The bridges between channels, of one server or of several: `/link`, and the relay of
//! what is written in a channel to the others. The rules the dashboard shares are in
//! `guild_channels::bridges::channel_links`.
mod command;
mod relay;

use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::module::{Command, Listener, Module};

/// The messages, with their text.
const WRITTEN: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

pub static MODULE: Module = Module {
    commands: &[Command::typed("link", |call| Box::pin(command::run(call)))],
    listeners: &[
        Listener::to(&[EventType::MessageCreate], WRITTEN, |heard| {
            Box::pin(relay::messages::on_message(heard))
        })
        .in_channel_order(),
        Listener::to(&[EventType::MessageUpdate], WRITTEN, |heard| {
            Box::pin(relay::messages::on_edited(heard))
        }),
        Listener::to(
            &[EventType::MessageDelete, EventType::MessageDeleteBulk],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(relay::messages::on_deleted(heard)),
        ),
        Listener::to(
            &[EventType::ReactionAdd],
            Intents::GUILD_MESSAGE_REACTIONS,
            |heard| Box::pin(relay::reactions::on_reaction(heard)),
        ),
        Listener::to(
            &[EventType::TypingStart],
            Intents::GUILD_MESSAGE_TYPING,
            |heard| Box::pin(relay::typing::on_typing(heard)),
        ),
        Listener::to(&[EventType::ChannelPinsUpdate], Intents::GUILDS, |heard| {
            Box::pin(relay::pins::on_pins_changed(heard))
        }),
        Listener::to(&[EventType::ThreadCreate], Intents::GUILDS, |heard| {
            Box::pin(relay::threads::on_opened(heard))
        }),
        Listener::to(&[EventType::ThreadDelete], Intents::GUILDS, |heard| {
            Box::pin(relay::threads::on_deleted(heard))
        }),
    ],
    ..Module::of(Some("channel_links"))
};
