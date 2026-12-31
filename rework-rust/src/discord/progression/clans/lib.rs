//! The clans on Discord: `/clan`, the bets their members make with their points, and what
//! goes by itself, the ends of seasons and the digests of the week. What the dashboard
//! shares is in `guild_clans`.
mod asked;
mod bets;
mod clan_command;
mod one_clan;

use guild_clans::{bets::expiry::expire_stale, seasons::end_those_due, weekly_digest};
use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::{
    module::{Command, Component, CustomId, Listener, Module, Requested, Task},
    server::servers::is_served_here,
};

/// As in the registry of the modules.
const CLANS: &str = "clans";

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("clan", |call| Box::pin(clan_command::run(call)))
            .completed_by(|call| Box::pin(clan_command::complete(call))),
    ],
    registered_prefixes: &["clan:", "bet:"],
    components: &[
        Component::menu(CustomId::StartsWith("bet:winner:"), |call| {
            Box::pin(bets::referees::name_winner(call))
        }),
        Component::button(CustomId::StartsWith("bet:"), |call| {
            Box::pin(bets::buttons::pressed(call))
        }),
    ],
    listeners: &[Listener::to(
        &[EventType::MemberUpdate],
        Intents::GUILD_MEMBERS,
        |heard| Box::pin(one_clan::on_change(heard)),
    )],
    tasks: &[
        Task {
            name: "clan-season-check",
            times: "*/15 * * * *",
            run: |engine| Box::pin(async move { Ok(end_those_due(engine, is_served_here).await?) }),
        },
        Task {
            name: "clan-bet-expiration",
            times: "*/15 * * * *",
            run: |engine| {
                Box::pin(async move { Ok(expire_stale(&engine.db, is_served_here).await?) })
            },
        },
        Task {
            name: "clan-weekly-digest",
            times: "20 * * * *",
            run: |engine| {
                Box::pin(async move {
                    let db = &engine.db;
                    Ok(weekly_digest::post_those_due(db, is_served_here).await?)
                })
            },
        },
    ],
    // The tournaments and the assistants of the MCP server, still in the TypeScript bot,
    // ask by these names.
    requests: &[
        Requested {
            name: "clan_predictions_open",
            run: |request| Box::pin(asked::open_predictions(request)),
        },
        Requested {
            name: "clan_predictions_settle",
            run: |request| Box::pin(asked::settle_predictions(request)),
        },
        Requested {
            name: "clan_bet_settle",
            run: |request| Box::pin(asked::settle(request)),
        },
        Requested {
            name: "clan_bet_void",
            run: |request| Box::pin(asked::void(request)),
        },
    ],
    ..Module::of(Some(CLANS))
};

/// `/paris` isn't in the registry of the modules: it says itself that the bets are off.
pub static BETS: Module = Module {
    commands: &[Command::typed("paris", |call| {
        Box::pin(bets::command::run(call))
    })],
    ..Module::of(None)
};
