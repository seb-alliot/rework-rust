//! The accounts of one member: `/dc`, the buttons of the alerts about them, the hourly
//! search of the young accounts, and the sanctions one account shares with the others. The links and the detections are in `guild_members`.
mod alerts;
mod asked;
mod by_staff;
mod command;
mod group;
mod group_sanctions;
mod hourly;
mod requests;

use discord_shared::module::{Command, Component, CustomId, Listener, Module, Requested, Task};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    commands: &[Command::typed("dc", |call| Box::pin(command::run(call)))],
    registered_prefixes: &["dc_"],
    components: &[
        Component::button(CustomId::StartsWith(group::BUTTON), |call| {
            Box::pin(group::open(call))
        }),
        Component::button(CustomId::StartsWith("dc_validate"), |call| {
            Box::pin(alerts::link(call))
        }),
        Component::button(CustomId::StartsWith("dc_reject"), |call| {
            Box::pin(alerts::dismiss(call))
        }),
    ],
    // The page of the module sets them, but its switch doesn't stop them: they are the
    // sanctions of the server.
    listeners: &[
        Listener::to(&[EventType::MemberAdd], Intents::GUILD_MEMBERS, |heard| {
            Box::pin(group_sanctions::on_arrival(heard))
        })
        .even_when_off(),
        Listener::to(
            &[EventType::MessageCreate],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(group_sanctions::on_message(heard)),
        )
        .even_when_off(),
        Listener::to(
            &[EventType::BanAdd, EventType::BanRemove],
            Intents::GUILD_MODERATION,
            |heard| Box::pin(group_sanctions::on_ban(heard)),
        )
        .even_when_off(),
        Listener::to(
            &[EventType::GuildAuditLogEntryCreate],
            Intents::GUILD_MODERATION,
            |heard| Box::pin(group_sanctions::on_audit_entry(heard)),
        )
        .even_when_off(),
    ],
    requests: &[
        Requested {
            name: "accounts_link",
            run: |request| Box::pin(asked::link(request)),
        },
        Requested {
            name: "accounts_unlink",
            run: |request| Box::pin(asked::unlink(request)),
        },
    ],
    tasks: &[Task {
        name: "dc-scan",
        times: "0 * * * *",
        run: |engine| Box::pin(hourly::scan(engine)),
    }],
    ..Module::of(Some("double_accounts"))
};
