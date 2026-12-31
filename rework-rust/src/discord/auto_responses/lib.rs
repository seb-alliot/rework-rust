//! The automatic answers on Discord: a message that holds the words, or follows the
//! pattern, the staff chose. Those of the tickets are given by `tickets::on_opening`, which
//! their module calls; those of the forms still by the TypeScript bot
//! (`apps/bot/src/services/features/autoResponseService.ts`).
mod actions;
mod messages;
mod role_colors;
mod threads;
pub mod tickets;

use discord_shared::module::{Listener, Module};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    listeners: &[Listener::to(
        &[EventType::MessageCreate],
        // Without the second, Discord leaves the text of the messages empty.
        Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT),
        |heard| Box::pin(messages::answer(heard)),
    )],
    ..Module::of(Some("auto_responses"))
};
