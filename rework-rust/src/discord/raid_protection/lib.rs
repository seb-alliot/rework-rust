//! What protects a server from raids: the locks and the raid mode, Shield and its levels,
//! the channels closed, the invitations watched, the captcha, what the staff decides of the
//! reports, what the pictures show, and the role of those who show the tag of the server.
//! What the dashboard shares is in `guild_raid_protection`.
mod arrivals;
mod blocked_profiles;
mod captcha;
mod cards;
mod departures;
mod files;
mod invitations;
mod kept_roles;
mod lockdown;
mod member_changes;
mod messages;
mod new_channels;
mod other_servers;
mod pictures;
mod protection;
mod raid_mode;
mod renewals;
mod reports;
mod rounds;
mod scams;
mod settings;
mod shield;
mod spam;
mod tag_role;
mod voice_captcha;

use runique::prelude::{DbErr, Serialize, StatusCode, serde_json, tracing};
use twilight_model::gateway::{Intents, event::EventType};

use base_discord::{DiscordError, Refusal, server_content::server::Member};
use base_web::response::Failure;
use discord_shared::{
    failures::Failed,
    module::{Command, Component, CustomId, Listener, Module, SentForm, Task},
};

/// As in the registry of the modules.
const RAID_PROTECTION: &str = "raid_protection";

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("protection", |call| Box::pin(protection::protection(call))),
        Command::typed("shield", |call| Box::pin(shield::shield(call))),
        Command::typed("reverify", |call| {
            Box::pin(captcha::reverify::reverify(call))
        }),
    ],
    registered_prefixes: &["rprot:"],
    prefixes_of_others: &[(voice_captcha::buttons::PREFIX, "security_verification")],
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
        Component::button(CustomId::StartsWith(reports::ACCEPT), |call| {
            Box::pin(reports::accept(call))
        }),
        Component::button(CustomId::StartsWith(reports::REFUSE), |call| {
            Box::pin(reports::refuse(call))
        }),
        Component::button(CustomId::StartsWith(reports::RESOLVE_ONE), |call| {
            Box::pin(reports::resolve_one(call))
        }),
        Component::button(CustomId::StartsWith(reports::DISMISS_ONE), |call| {
            Box::pin(reports::dismiss_one(call))
        }),
        Component::button(CustomId::StartsWith(pictures::decisions::CONFIRM), |call| {
            Box::pin(pictures::decisions::confirm(call))
        }),
        Component::button(CustomId::StartsWith(pictures::decisions::DISMISS), |call| {
            Box::pin(pictures::decisions::dismiss(call))
        }),
        // Neither does it know this one.
        Component::button(CustomId::StartsWith(captcha::keypad::PRESSED), |call| {
            Box::pin(captcha::keypad::press(call))
        }),
        Component::button(
            CustomId::StartsWith(voice_captcha::buttons::PREFIX),
            |call| Box::pin(voice_captcha::buttons::press(call)),
        ),
    ],
    // The registry forgets this one: it answers even once the module is off.
    forms: &[SentForm::new(
        CustomId::StartsWith(reports::REFUSAL),
        |call| Box::pin(reports::refused(call)),
    )],
    listeners: &[
        Listener::to(
            &[EventType::InviteCreate],
            Intents::GUILD_INVITES,
            |heard| Box::pin(invitations::on_creation(heard)),
        ),
        Listener::to(
            &[EventType::MemberUpdate],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(member_changes::on_change(heard)),
        ),
        Listener::to(&[EventType::MemberAdd], Intents::GUILD_MEMBERS, |heard| {
            Box::pin(arrivals::on_arrival(heard))
        })
        .even_when_off(),
        Listener::to(
            &[EventType::MemberRemove],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(departures::on_departure(heard)),
        ),
        Listener::to(&[EventType::BanAdd], Intents::GUILD_MODERATION, |heard| {
            Box::pin(departures::on_ban(heard))
        }),
        Listener::to(&[EventType::ChannelCreate], Intents::GUILDS, |heard| {
            Box::pin(new_channels::on_creation(heard))
        }),
        Listener::to(
            &[EventType::MessageCreate],
            Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT),
            |heard| Box::pin(messages::on_message(heard)),
        ),
        Listener::to(
            &[EventType::MessageDelete, EventType::MessageDeleteBulk],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(captcha::deleted::on_deletion(heard)),
        ),
        Listener::to(
            &[EventType::VoiceStateUpdate],
            Intents::GUILD_VOICE_STATES,
            |heard| Box::pin(voice_captcha::entrances::on_move(heard)),
        ),
        Listener::to(
            &[EventType::TypingStart],
            Intents::GUILD_MESSAGE_TYPING,
            |heard| {
                Box::pin(async move {
                    spam::on_typing(heard);
                    Ok(())
                })
            },
        ),
    ],
    tasks: &[
        Task {
            name: "raid-protection-tick",
            times: "* * * * *",
            run: |engine| Box::pin(rounds::every_minute(engine)),
        },
        Task {
            name: "raid-protection-locks-renew",
            times: "30 * * * *",
            run: |engine| Box::pin(rounds::every_hour(engine)),
        },
        Task {
            name: "member-role-snapshots-prune",
            times: "55 3 * * *",
            run: |engine| Box::pin(kept_roles::forget_old_ones(engine)),
        },
    ],
    requests: &[
        arrivals::asked::VERDICT,
        arrivals::asked::RAID_OVER,
        captcha::held::RELEASE,
        pictures::CATALOGUE_CHANGED,
    ],
    ..Module::of(Some(RAID_PROTECTION))
};

/// The member an event tells of, as described everywhere else.
fn described(member: &impl Serialize) -> Option<Member> {
    serde_json::from_value(serde_json::to_value(member).ok()?).ok()
}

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
