//! `/rpg` and its screens. Each reads and writes through `guild_adventures`.
pub mod arena;
pub mod bag_screens;
pub mod bestiary;
pub mod catalog;
pub mod character;
pub mod dungeons;
pub mod fights;
pub mod fishing;
pub mod goals;
pub mod guilds;
pub mod hub;
pub mod journeys;
pub mod shops;
pub mod staff;
pub mod workshop;

use runique::prelude::AEngine;

use discord_shared::{
    checks::failures::Failed,
    module::{Command, Component, CustomId, Module, SentForm, Task},
    server::servers::is_still_served,
};
use guild_adventures::black_market::cycle::run_cycle;
use hub::routing;
use staff::{drops, resets};

/// As in the registry of the modules, which the commands of the economy and the Tower are in
/// too.
const ECONOMY: &str = "economy";

pub static MODULE: Module = Module {
    registered_prefixes: &["rpg:", "rpg_"],
    commands: &[Command::typed("rpg", |call| {
        Box::pin(routing::opened(call))
    })],
    components: &[
        Component::button(CustomId::StartsWith("rpg:"), |call| {
            Box::pin(routing::pressed(call))
        }),
        Component::menu(CustomId::StartsWith("rpg:"), |call| {
            Box::pin(routing::pressed(call))
        }),
        Component::button(CustomId::StartsWith(drops::CLAIM), |call| {
            Box::pin(drops::claimed(call))
        }),
        Component::button(CustomId::StartsWith(resets::CONFIRM), |call| {
            Box::pin(resets::confirmed(call))
        }),
        Component::button(CustomId::Is(resets::CANCEL), |call| {
            Box::pin(resets::cancelled(call))
        }),
    ],
    forms: &[SentForm::new(CustomId::StartsWith("rpg:"), |call| {
        Box::pin(routing::sent(call))
    })],
    tasks: &[Task {
        name: "black-market-cycle",
        times: "* * * * *",
        run: |engine| Box::pin(visit_black_markets(engine)),
    }],
    ..Module::of(Some(ECONOMY))
};

/// `/quests` has its own key in the registry: a server may have it without the game.
pub static QUESTS: Module = Module {
    commands: &[Command::typed("quests", |call| {
        Box::pin(goals::listed::show(call))
    })],
    ..Module::of(Some("quests"))
};

async fn visit_black_markets(engine: &AEngine) -> Result<(), Failed> {
    run_cycle(&engine.db, |guild_id| Box::pin(is_still_served(guild_id))).await;
    Ok(())
}
