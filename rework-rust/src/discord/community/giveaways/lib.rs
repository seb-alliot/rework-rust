//! The draws on Discord: `/giveaway`, the buttons of the announcements, who leaves the
//! server, and the draws whose time has come. What the dashboard shares is in
//! `guild_giveaways`.
mod buttons;
mod command;
mod completion;
mod decisions;
mod list;
mod starting;

use runique::prelude::tracing;
use twilight_model::gateway::{
    Intents,
    event::{Event, EventType},
};

use discord_shared::{
    checks::failures::Failed,
    module::{Command, Component, CustomId, Heard, Listener, Module, Task},
    server::servers::is_served_here,
};
use guild_giveaways::draws;

// Each is followed by the identifier of the draw.
const JOIN: &str = "giveaway_join:";
const CHECK: &str = "giveaway_check:";
/// Then the page, once turned: `giveaway_list:{id}:{page}`.
const LIST: &str = "giveaway_list:";
const APPROVE: &str = "giveaway_val_approve:";
const DRAW_AGAIN: &str = "giveaway_val_reroll:";

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("giveaway", |call| Box::pin(command::giveaway(call)))
            .completed_by(|call| Box::pin(completion::complete(call))),
    ],
    registered_prefixes: &[JOIN, APPROVE, DRAW_AGAIN],
    components: &[
        Component::button(CustomId::StartsWith(JOIN), |call| {
            Box::pin(buttons::enter_or_leave(call))
        }),
        Component::button(CustomId::StartsWith(CHECK), |call| {
            Box::pin(buttons::check(call))
        }),
        Component::button(CustomId::StartsWith(LIST), |call| {
            Box::pin(list::list(call))
        }),
        Component::button(CustomId::StartsWith(APPROVE), |call| {
            Box::pin(decisions::approve(call))
        }),
        Component::button(CustomId::StartsWith(DRAW_AGAIN), |call| {
            Box::pin(decisions::draw_again(call))
        }),
    ],
    listeners: &[Listener::to(
        &[EventType::MemberRemove],
        Intents::GUILD_MEMBERS,
        |heard| Box::pin(forget_who_left(heard)),
    )],
    tasks: &[Task {
        name: "giveaways-expiration",
        times: "* * * * *",
        run: |engine| Box::pin(async move { Ok(draws::end_due(engine, is_served_here).await?) }),
    }],
    ..Module::of(Some("giveaways"))
};

async fn forget_who_left(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MemberRemove(left)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    // Bots never enter.
    if left.user.bot {
        return Ok(());
    }
    let user_id = left.user.id.to_string();
    let count = draws::leave_draws(&heard.engine, guild_id, &user_id).await?;
    if count > 0 {
        tracing::info!(
            guild_id,
            user_id,
            count,
            "membre parti retiré des giveaways"
        );
    }
    Ok(())
}
