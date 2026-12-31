//! The lotteries on Discord: the buttons of their announcements and of the requests for
//! tickets, and what happens to them every minute. What the dashboard shares is in
//! `guild_lotteries`.
mod buttons;

use discord_shared::{
    module::{Component, CustomId, Module, Task},
    server::servers::is_still_served,
};
use guild_lotteries::cycle;

/// Followed by what is done, the identifier of the lottery and, for some, an offer or a
/// request: `lottery:buy:{id}:{place}`.
const PREFIX: &str = "lottery:";

pub static MODULE: Module = Module {
    registered_prefixes: &[PREFIX],
    components: &[Component::button(CustomId::StartsWith(PREFIX), |call| {
        Box::pin(buttons::answer(call))
    })],
    tasks: &[Task {
        name: "lottery-cycle",
        times: "* * * * *",
        run: |engine| {
            Box::pin(async move {
                cycle::run_cycle(&engine.db, |id| Box::pin(is_still_served(id))).await;
                Ok(())
            })
        },
    }],
    ..Module::of(Some("lottery"))
};
