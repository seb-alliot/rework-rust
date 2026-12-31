//! The confidential cell on Discord: `/confidential` and its message in a channel, where a
//! member writes to it with or without their name, and what it watches and recalls by
//! itself. What the dashboard shares is in `guild_wellbeing`.
//!
//! Who reports something without their name leaves no trace of it: neither in the case, nor
//! in the alert, nor in what the bot counts and logs.
mod command;
mod distress;
mod presence;
mod reminders;
mod reports;
mod retention;
mod roles;
mod sanctions;

use discord_shared::{
    checks::failures::Failed,
    module::{Command, Component, CustomId, Listener, Module, Requested, SentForm, Task},
    server::servers::runs,
};
use entities_support::wellbeing_config as config;
use runique::prelude::*;
use twilight_model::gateway::{Intents, event::EventType};

/// As in the registry of the modules.
const WELLBEING: &str = "wellbeing";

pub static MODULE: Module = Module {
    registered_prefixes: &["wellbeing:"],
    hides_who_uses_it: true,
    commands: &[Command::typed("confidential", |call| {
        Box::pin(command::run(call))
    })],
    components: &[
        Component::button(CustomId::StartsWith(command::WRITE_BUTTON), |call| {
            Box::pin(command::open_from_panel(call))
        }),
        Component::button(CustomId::Is("wellbeing:resources"), |call| {
            Box::pin(command::show_resources(call))
        }),
    ],
    forms: &[SentForm::new(
        CustomId::StartsWith(command::REPORT_FORM),
        |call| Box::pin(command::report(call)),
    )],
    listeners: &[
        Listener::to(
            &[EventType::MessageCreate],
            Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT),
            |heard| Box::pin(distress::on_message(heard)),
        ),
        Listener::to(
            &[EventType::MemberAdd, EventType::MemberRemove],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(presence::on_move(heard)),
        ),
        Listener::to(
            &[EventType::GuildAuditLogEntryCreate],
            Intents::GUILD_MODERATION,
            |heard| Box::pin(roles::on_entry(heard)),
        ),
    ],
    tasks: &[
        Task {
            name: "wellbeing-reminders",
            times: "20 * * * *",
            run: |engine| Box::pin(reminders::send_due(engine)),
        },
        Task {
            name: "wellbeing-cases-prune",
            times: "58 3 * * *",
            run: |engine| Box::pin(retention::erase_expired(engine)),
        },
    ],
    // Told by the TypeScript bot, where the sanctions of both are announced and the module
    // is turned off.
    requests: &[
        Requested {
            name: "cell_sanction",
            run: |request| Box::pin(sanctions::on_sanction(request)),
        },
        Requested {
            name: "cell_closing",
            run: |request| Box::pin(reminders::dissolution::tell_planned(request)),
        },
    ],
    ..Module::of(Some(WELLBEING))
};

async fn config_of(db: &ADb, guild_id: &str) -> Result<Option<config::Model>, DbErr> {
    search!(config::Entity => GuildId eq guild_id)
        .first(db)
        .await
}

/// The cell of the server, while it is open and its module on.
async fn open_cell(engine: &AEngine, guild_id: &str) -> Result<Option<config::Model>, Failed> {
    let config = config_of(&engine.db, guild_id).await?;
    let Some(config) = config.filter(|config| config.enabled) else {
        return Ok(None);
    };
    Ok(runs(engine, guild_id, WELLBEING).await?.then_some(config))
}
