//! The server the staff works on: `/staffserver`, the roles copied from one server to the
//! other as they change, and who joins or leaves the staff. What the dashboard shares is in
//! `guild_staff_server`.
mod command;
mod following;
mod joining_staff;
mod leaving_staff;

use discord_shared::module::{Command, Component, CustomId, Listener, Module};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    commands: &[Command::typed("staffserver", |call| {
        Box::pin(command::run(call))
    })],
    registered_prefixes: &[leaving_staff::BUTTON],
    components: &[Component::button(
        CustomId::StartsWith(leaving_staff::BUTTON),
        |call| Box::pin(leaving_staff::use_button(call)),
    )],
    listeners: &[
        Listener::to(
            &[EventType::MemberUpdate],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(following::on_change(heard)),
        ),
        Listener::to(&[EventType::MemberAdd], Intents::GUILD_MEMBERS, |heard| {
            Box::pin(following::on_arrival(heard))
        }),
    ],
    ..Module::of(Some("staff_server"))
};
