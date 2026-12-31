//! `/tower` and `/raid`: the Tower, climbed alone or by clan, and the boss a whole server
//! fights. The climbs and the raids themselves are in `guild_economy`.
pub mod clan;
pub mod climb;
pub mod guide;
pub mod home;
pub mod raids;
pub mod rankings;
pub mod shop;
pub mod tasks;

use discord_shared::module::{Command, Component, CustomId, Module, Task};
use raids::{attack, top, week};

/// As in the registry of the modules, which the commands of the economy and `/rpg` are in
/// too.
const ECONOMY: &str = "economy";

pub static MODULE: Module = Module {
    registered_prefixes: &["twr:"],
    commands: &[
        Command::typed("tower", |call| Box::pin(home::open(call))),
        Command::typed("raid", |call| Box::pin(top::show(call))),
    ],
    components: &[
        Component::button(CustomId::StartsWith("twr:"), |call| {
            Box::pin(home::press(call))
        }),
        Component::menu(CustomId::StartsWith("twr:"), |call| {
            Box::pin(home::press(call))
        }),
        Component::button(CustomId::Is("rpg_raid_attack"), |call| {
            Box::pin(attack::from_announcement(call))
        }),
    ],
    tasks: &[
        Task {
            name: "raid-cycle",
            times: "* * * * *",
            run: |engine| Box::pin(week::run_cycle(engine)),
        },
        Task {
            name: "clan-tower-cycle",
            times: "* * * * *",
            run: |engine| Box::pin(clan::run_cycle(engine)),
        },
        Task {
            name: "tower-idle-expiration",
            times: "*/5 * * * *",
            run: |engine| Box::pin(tasks::settle_idle(engine)),
        },
        Task {
            name: "tower-daily-podium",
            times: "*/15 * * * *",
            run: |engine| Box::pin(tasks::pay_podiums(engine)),
        },
    ],
    requests: &[week::SETTLED_FOR_SEASON],
    ..Module::of(Some(ECONOMY))
};
