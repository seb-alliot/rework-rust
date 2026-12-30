//! The welcome on Discord: what follows an arrival, a departure and a boost, the thread
//! opened for a newcomer with its menu, and the removal of the threads left aside. What
//! the dashboard shares is in `guild_welcome` and `guild_welcome_experiments`.
mod admission;
mod arrivals;
mod boosts;
mod departures;
mod greeting;
mod joined_roles;
mod kept_messages;
mod marks;
mod menu;
mod newcomer;
mod texts;
mod thread;
mod turns;

use discord_shared::module::{Component, CustomId, Listener, Module, Task};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    // The registry forgets the menu, which kept giving roles once the module was off.
    registered_prefixes: &[menu::BUTTON, menu::LIST],
    components: &[
        Component::button(CustomId::StartsWith(menu::BUTTON), |call| {
            Box::pin(menu::answer(call))
        }),
        Component::menu(CustomId::Is(menu::LIST), |call| {
            Box::pin(menu::answer(call))
        }),
    ],
    listeners: &[
        Listener::to(&[EventType::MemberAdd], Intents::GUILD_MEMBERS, |heard| {
            Box::pin(arrivals::follow(heard))
        }),
        Listener::to(
            &[EventType::MemberRemove],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(departures::follow(heard)),
        ),
        Listener::to(
            &[EventType::MemberUpdate],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(boosts::follow(heard)),
        ),
    ],
    tasks: &[Task {
        name: "welcome-thread-cleanup",
        times: "25 * * * *",
        run: |engine| Box::pin(thread::cleanup::remove_quiet_threads(engine)),
    }],
    ..Module::of(Some("welcome_goodbye"))
};
