//! The automations a server draws: what starts them, on Discord or in the other modules, and
//! what they do there. The graphs, their engine and what they remember are in
//! `guild_workflows`, which the dashboard shares.
pub mod actions;
pub mod clicks;
pub mod due;
pub mod effects;
pub mod from_dashboard;
pub mod launching;
pub mod listening;
pub mod reading;
pub mod received;
pub mod triggers;

use discord_shared::module::{Component, CustomId, Module, Task};

/// As in the registry of the modules.
pub const WORKFLOWS: &str = "workflows";

pub static MODULE: Module = Module {
    listeners: listening::LISTENERS,
    components: &[
        Component::button(CustomId::StartsWith("wfbtn:"), |call| {
            Box::pin(clicks::button::press(call))
        }),
        Component::menu(CustomId::StartsWith(clicks::menu::PREFIX), |call| {
            Box::pin(clicks::menu::choose(call))
        }),
    ],
    tasks: &[
        Task {
            name: "workflow-resume",
            times: "* * * * *",
            run: |engine| Box::pin(due::resumed::resume(engine)),
        },
        Task {
            name: "workflow-schedule",
            times: "* * * * *",
            run: |engine| Box::pin(due::scheduled::start(engine)),
        },
        Task {
            name: "workflow-member-days",
            times: "*/10 * * * *",
            run: |engine| Box::pin(due::member_days::start(engine)),
        },
        Task {
            name: "workflow-temporary-roles",
            times: "* * * * *",
            run: |engine| Box::pin(due::temporary_roles::take_back(engine)),
        },
        Task {
            name: "workflow-executions-prune",
            times: "25 4 * * *",
            run: |engine| Box::pin(due::pruned::erase(engine)),
        },
    ],
    requests: &[received::EVENT, from_dashboard::test::TRY],
    before_stop: Some(|_| Box::pin(launching::finish())),
    ..Module::of(Some(WORKFLOWS))
};
