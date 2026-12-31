//! The reputation on Discord: `/rep`, and thanking by a reaction under a message. The menu
//! of a member and of a message still thank from the TypeScript bot.
mod check;
mod give;
mod reaction;
mod refusals;
mod top;

use discord_shared::{
    checks::failures::Failed,
    module::{Command, Listener, Module},
    sending::calls::CommandCall,
};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    commands: &[Command::typed("rep", |call| Box::pin(rep(call)))],
    listeners: &[Listener::to(
        &[EventType::ReactionAdd],
        Intents::GUILD_MESSAGE_REACTIONS,
        |heard| Box::pin(reaction::thank(heard)),
    )],
    ..Module::of(Some("reputation"))
};

async fn rep(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    match call.path().as_slice() {
        ["give"] => give::give(call, guild_id).await,
        ["check"] => check::check(call, guild_id).await,
        ["top"] => top::top(call, guild_id).await,
        _ => Ok(()),
    }
}
