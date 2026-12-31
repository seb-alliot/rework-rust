//! What protects a server by itself: the channel that traps spam bots, the lock on
//! administrator permissions, the filters of the messages and the rules of Discord's own
//! AutoMod, the mentions taken back and the bots kept out, and AegisAI, which scores what is
//! written.
mod admin_lock;
mod aegis;
pub mod auto_sanction;
mod bots_kept_out;
mod discord_filters;
mod emoji_bans;
mod ghost_ping;
mod honeypot;
pub mod message_filters;
mod native_rules;

use runique::prelude::DbErr;
use twilight_model::gateway::{Intents, event::EventType};

use base_discord::{DiscordError, Refusal};
use base_web::response::Failure;
use discord_shared::{
    failures::Failed,
    module::{Command, Component, CustomId, Listener, Module, SentForm, Task},
};

/// As in the registry of the modules.
const AUTOMOD: &str = "automod";

/// Without the second, Discord leaves the text of the messages empty.
const TO_READ_THEM: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

pub static MODULE: Module = Module {
    commands: &[Command::typed("bypass", |call| {
        Box::pin(bots_kept_out::command::bypass(call))
    })],
    registered_prefixes: &[admin_lock::answers::BUTTON, admin_lock::answers::FORM],
    components: &[
        Component::button(CustomId::StartsWith(admin_lock::answers::BUTTON), |call| {
            Box::pin(admin_lock::answers::ask_why(call))
        }),
        // The registry forgets this one: it answers even once the module is off.
        Component::button(CustomId::StartsWith(honeypot::MISTAKE), |call| {
            Box::pin(honeypot::mistake::forgive(call))
        }),
        // The registry forgets this one too.
        Component::menu(CustomId::StartsWith(emoji_bans::panel::PREFIX), |call| {
            Box::pin(emoji_bans::panel::on_choice(call))
        }),
        // Nor does it know this one.
        Component::button(CustomId::StartsWith(aegis::buttons::PREFIX), |call| {
            Box::pin(aegis::buttons::decide(call))
        }),
    ],
    forms: &[SentForm::new(
        CustomId::StartsWith(admin_lock::answers::FORM),
        |call| Box::pin(admin_lock::answers::decide(call)),
    )],
    listeners: &[
        Listener::to(&[EventType::MessageCreate], TO_READ_THEM, |heard| {
            Box::pin(honeypot::on_message(heard))
        }),
        Listener::to(&[EventType::MessageCreate], TO_READ_THEM, |heard| {
            Box::pin(message_filters::on_message(heard))
        }),
        Listener::to(
            &[EventType::AutoModerationActionExecution],
            Intents::AUTO_MODERATION_EXECUTION.union(Intents::MESSAGE_CONTENT),
            |heard| Box::pin(discord_filters::on_execution(heard)),
        ),
        Listener::to(
            &[EventType::GuildAuditLogEntryCreate],
            Intents::GUILD_MODERATION,
            |heard| Box::pin(admin_lock::on_entry(heard)),
        ),
        Listener::to(
            &[
                EventType::MessageCreate,
                EventType::MessageUpdate,
                EventType::MessageDelete,
            ],
            TO_READ_THEM,
            |heard| Box::pin(ghost_ping::on_message(heard)),
        ),
        Listener::to(&[EventType::MemberAdd], Intents::GUILD_MEMBERS, |heard| {
            Box::pin(bots_kept_out::on_arrival(heard))
        }),
        Listener::to(
            &[EventType::MessageCreate, EventType::MessageUpdate],
            TO_READ_THEM,
            |heard| Box::pin(aegis::messages::on_message(heard)),
        ),
        Listener::to(
            &[EventType::MemberAdd, EventType::MemberUpdate],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(aegis::nicknames::on_member(heard)),
        ),
    ],
    tasks: &[
        Task {
            name: "honeypot-graces",
            times: "* * * * *",
            run: |engine| Box::pin(honeypot::graces::take_up(engine)),
        },
        Task {
            name: "automod-slowmodes",
            times: "* * * * *",
            run: |engine| Box::pin(message_filters::lift_overdue(engine)),
        },
        Task {
            name: "aegis-watch",
            times: "* * * * *",
            run: |engine| Box::pin(aegis::watch(engine)),
        },
        Task {
            name: "aegis-prune",
            times: "50 3 * * *",
            run: |engine| Box::pin(aegis::retention::erase_the_old(engine)),
        },
    ],
    requests: &[
        native_rules::ON_FILTERS,
        native_rules::ON_NICKNAMES,
        aegis::from_dashboard::STATUS,
        aegis::from_dashboard::SEND_HISTORY,
    ],
    before_stop: Some(|engine| Box::pin(aegis::queue::stop(engine))),
    ..Module::of(Some(AUTOMOD))
};

fn refused(error: DiscordError) -> Failed {
    Refusal::from(error).into()
}

fn failed(failure: Failure) -> Failed {
    match failure {
        Failure::Db(error) => error.into(),
        Failure::Discord(error) => refused(error),
        Failure::Refused(status, why) => DbErr::Custom(format!("{status} : {why}")).into(),
    }
}
