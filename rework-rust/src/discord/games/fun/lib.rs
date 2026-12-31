//! The module `fun`: the games played in the channels of a server, their scores, and
//! `/excuse`. What the dashboard shares is in `guild_fun`.
mod channels;
mod excuse;
mod scores;
mod statistics;

use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::module::{Command, Component, CustomId, Listener, Module};
use guild_fun::emoji_riddles::riddle_under_way::{HINT, SKIP};

const WRITTEN: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("counting-stats", |call| Box::pin(statistics::show(call))),
        Command::typed("excuse", |call| Box::pin(excuse::find(call))),
    ],
    registered_prefixes: &["funriddle:"],
    components: &[
        Component::button(CustomId::Is(HINT), |call| {
            Box::pin(channels::riddle_buttons::hint(call))
        }),
        Component::button(CustomId::Is(SKIP), |call| {
            Box::pin(channels::riddle_buttons::skip(call))
        }),
    ],
    listeners: &[
        // Each game reads where it stands, then writes it: a 6 sent right after a 5 must be
        // judged after it.
        Listener::to(&[EventType::MessageCreate], WRITTEN, |heard| {
            Box::pin(channels::play(heard))
        })
        .in_channel_order(),
        Listener::to(
            &[EventType::MessageUpdate, EventType::MessageDelete],
            WRITTEN,
            |heard| Box::pin(channels::watch_last_number(heard)),
        )
        .in_channel_order(),
    ],
    ..Module::of(Some("fun"))
};
