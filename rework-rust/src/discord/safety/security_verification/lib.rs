//! The proof of identity on Discord: who the staff asks it of, the button that starts it,
//! the newcomers it is asked of, and what the staff decides of an account that looks like
//! another. The link and what proving it changes are in `guild_moderation` and
//! `guild_members`.
mod arrivals;
mod asked_by_staff;
mod expiry;
mod start;
mod threshold_reached;
mod two_accounts;

use discord_shared::module::{Command, Component, CustomId, Listener, Module, Task};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("request-verification", |call| {
            Box::pin(asked_by_staff::typed(call))
        }),
        Command::on_member("Request verification", |call| {
            Box::pin(asked_by_staff::from_menu(call))
        }),
    ],
    registered_prefixes: &["secverif_", threshold_reached::ASK],
    components: &[
        Component::button(CustomId::StartsWith("secverif_start_"), |call| {
            Box::pin(start::open(call))
        }),
        Component::button(CustomId::StartsWith(two_accounts::SAME), |call| {
            Box::pin(two_accounts::link(call))
        }),
        Component::button(CustomId::StartsWith(two_accounts::DIFFERENT), |call| {
            Box::pin(two_accounts::dismiss(call))
        }),
        Component::button(CustomId::StartsWith(threshold_reached::ASK), |call| {
            Box::pin(threshold_reached::ask_now(call))
        }),
    ],
    listeners: &[Listener::to(
        &[EventType::MemberAdd],
        Intents::GUILD_MEMBERS,
        |heard| Box::pin(arrivals::follow(heard)),
    )],
    tasks: &[Task {
        name: "security-verification-expiry",
        times: "40 */6 * * *",
        run: |engine| Box::pin(expiry::end_old_ones(engine)),
    }],
    ..Module::of(Some("security_verification"))
};
