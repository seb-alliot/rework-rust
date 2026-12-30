//! What protects a server from raids: the locks and the raid mode, Shield and its levels,
//! the channels closed, the invitations watched, and the role of those who show the tag of
//! the server. What the dashboard shares is in `guild_raid_protection`.
//!
//! The arrivals, the captcha, the filters of the messages and the reports are still with
//! the TypeScript bot: the module can't be taken over yet.
mod cards;
mod invitations;
mod lockdown;
mod protection;
mod raid_mode;
mod renewals;
mod settings;
mod shield;
mod tag_role;

use runique::prelude::{DbErr, StatusCode, tracing};
use twilight_model::gateway::{Intents, event::EventType};

use base_discord::{DiscordError, Refusal};
use base_web::response::Failure;
use discord_shared::{
    failures::Failed,
    module::{Command, Component, CustomId, Listener, Module, Task},
};

/// As in the registry of the modules.
const RAID_PROTECTION: &str = "raid_protection";

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("protection", |call| Box::pin(protection::protection(call))),
        Command::typed("shield", |call| Box::pin(shield::shield(call))),
    ],
    registered_prefixes: &["rprot:"],
    components: &[
        Component::button(CustomId::StartsWith(raid_mode::TURN_OFF), |call| {
            Box::pin(raid_mode::turn_off(call))
        }),
        Component::button(CustomId::StartsWith(invitations::APPROVE), |call| {
            Box::pin(invitations::decisions::approve(call))
        }),
        Component::button(CustomId::StartsWith(invitations::REJECT), |call| {
            Box::pin(invitations::decisions::reject(call))
        }),
        // The registry forgets this one: it answers even once the module is off.
        Component::button(CustomId::StartsWith(shield::SET), |call| {
            Box::pin(shield::set_from_panel(call))
        }),
    ],
    listeners: &[
        Listener::to(
            &[EventType::InviteCreate],
            Intents::GUILD_INVITES,
            |heard| Box::pin(invitations::on_creation(heard)),
        ),
        Listener::to(
            &[EventType::MemberUpdate],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(tag_role::on_member_change(heard)),
        ),
    ],
    tasks: &[
        Task {
            name: "raid-protection-tick",
            times: "* * * * *",
            run: |engine| Box::pin(raid_mode::end_overdue(engine)),
        },
        Task {
            name: "raid-protection-locks-renew",
            times: "30 * * * *",
            run: |engine| Box::pin(renewals::renew(engine)),
        },
    ],
    ..Module::of(Some(RAID_PROTECTION))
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

/// What a refusal says to who asked; what broke is told as for any other command.
fn told(failure: Failure) -> Result<String, Failed> {
    if let Failure::Refused(status, said) = &failure
        && *status != StatusCode::INTERNAL_SERVER_ERROR
        && let Some(said) = said["error"].as_str()
    {
        return Ok(said.to_string());
    }
    tracing::warn!(?failure, "protection non changée");
    Err(failed(failure))
}
