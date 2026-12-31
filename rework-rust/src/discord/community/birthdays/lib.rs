//! The birthdays on Discord: `/birthday`, the form of the permanent message, the buttons
//! under an announcement, and the party of the day. The TypeScript bot still draws the
//! calendar.
mod answers;
mod celebration;
mod command;
mod counters;
mod date_form;
mod departures;
mod gifts;
mod wishes;

use discord_shared::module::{Command, Component, CustomId, Listener, Module, SentForm, Task};
use twilight_model::gateway::{Intents, event::EventType};

const BIRTHDAYS: &str = "birthdays";

/// The registry gives this module no prefix: its buttons aren't counted, and each one
/// checks by itself that the module is on.
pub static MODULE: Module = Module {
    commands: &[Command::typed("birthday", |call| {
        Box::pin(command::birthday(call))
    })],
    components: &[
        Component::button(CustomId::Is(counters::WISH), |call| {
            Box::pin(wishes::wish(call))
        }),
        Component::button(CustomId::Is(counters::GIFT), |call| {
            Box::pin(gifts::open(call))
        }),
        Component::button(CustomId::Is(date_form::PANEL), |call| {
            Box::pin(date_form::open(call))
        }),
    ],
    forms: &[
        SentForm::new(CustomId::Is(date_form::FORM), |call| {
            Box::pin(date_form::sent(call))
        }),
        SentForm::new(CustomId::StartsWith(gifts::FORM), |call| {
            Box::pin(gifts::sent(call))
        }),
    ],
    listeners: &[Listener::to(
        &[EventType::MemberRemove],
        Intents::GUILD_MEMBERS,
        |heard| Box::pin(departures::forget_who_left(heard)),
    )
    .even_when_off()],
    tasks: &[Task {
        name: BIRTHDAYS,
        times: "*/5 * * * *",
        run: |engine| Box::pin(celebration::pass(engine)),
    }],
    ..Module::of(Some(BIRTHDAYS))
};
