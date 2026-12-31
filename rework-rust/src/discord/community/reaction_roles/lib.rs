//! The menus of roles on Discord: the clicks on their buttons, the numbers these show,
//! and the staff told when a menu stops working. What the dashboard shares is in
//! `guild_reaction_roles`.
mod bot_access;
mod click;
mod click_counts;
mod count_refreshes;
mod deletions;
mod holders;
mod one_at_a_time;
mod role_change;
mod staff_alerts;

use discord_shared::module::{Component, CustomId, Listener, Module};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    registered_prefixes: &["role_toggle:"],
    components: &[Component::button(
        CustomId::StartsWith("role_toggle:"),
        |call| Box::pin(click::answer(call)),
    )],
    listeners: &[
        Listener::to(
            &[EventType::MemberUpdate],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(holders::follow_changes(heard)),
        ),
        Listener::to(
            &[EventType::MemberRemove],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(holders::follow_departure(heard)),
        ),
        Listener::to(&[EventType::RoleDelete], Intents::GUILDS, |heard| {
            Box::pin(deletions::follow_role(heard))
        }),
        Listener::to(
            &[EventType::MessageDelete, EventType::MessageDeleteBulk],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(deletions::follow_messages(heard)),
        ),
    ],
    ..Module::of(Some("reaction_roles"))
};
