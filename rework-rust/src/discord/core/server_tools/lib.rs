//! What the staff does with the server itself: its roles, its channels, its emojis, and who
//! of them is on duty. The cards of a role, a channel or an emoji are also those the
//! journals open.
mod answers;
pub mod cards;
mod channels;
mod duty;
mod emojis;
mod roles;
mod self_service;
mod staff_panel;

use discord_shared::module::{Command, Component, CustomId, Module};

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("channel", |call| Box::pin(channels::run(call))),
        Command::typed("duty", |call| Box::pin(duty::run(call))),
        Command::typed("emojis", |call| Box::pin(emojis::run(call))),
        Command::typed("role", |call| Box::pin(roles::run(call))),
        Command::typed("staff-panel", |call| Box::pin(staff_panel::post_one(call))),
    ],
    components: &[
        Component::button(CustomId::StartsWith(duty::BUTTON), |call| {
            Box::pin(duty::press(call))
        }),
        Component::button(CustomId::StartsWith(staff_panel::ROLE_BUTTON), |call| {
            Box::pin(staff_panel::take_or_leave(call))
        }),
        Component::menu(CustomId::StartsWith(emojis::MENU), |call| {
            Box::pin(emojis::choose_roles(call))
        }),
    ],
    ..Module::of(None)
};
