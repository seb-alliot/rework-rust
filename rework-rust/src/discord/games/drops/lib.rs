//! The drops on Discord: the button that picks one up, and what happens to them every
//! minute. The rest is in `guild_drops::falling`.
mod claim;

use discord_shared::{
    module::{Component, CustomId, Module, Task},
    server::servers::is_served_here,
};
use guild_drops::falling;

/// Followed by the identifier of the drop.
const CLAIM: &str = "drop_claim:";

pub static MODULE: Module = Module {
    registered_prefixes: &[CLAIM],
    components: &[Component::button(CustomId::StartsWith(CLAIM), |call| {
        Box::pin(claim::claim(call))
    })],
    tasks: &[Task {
        name: "drop-cycle",
        times: "* * * * *",
        run: |engine| {
            Box::pin(async move {
                falling::run_cycle(engine, is_served_here).await;
                Ok(())
            })
        },
    }],
    ..Module::of(Some("drops"))
};
