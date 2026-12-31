//! The meetings of the staff: `/meeting`, the buttons of the announcement, who comes in the
//! channel of the meeting, and what is told when it starts and ends. What the dashboard
//! shares is in `guild_staff::agenda::planned_meetings`.
mod asked;
mod coming;
mod command;
mod nearby;
mod reminders;

use discord_shared::module::{
    Command, Component, CustomId, Listener, Module, Requested, SentForm, Task,
};
use twilight_model::gateway::{Intents, event::EventType};

pub static MODULE: Module = Module {
    commands: &[Command::typed("meeting", |call| {
        Box::pin(command::run(call))
    })],
    registered_prefixes: &[coming::BUTTON, coming::FORM],
    components: &[Component::button(
        CustomId::StartsWith(coming::BUTTON),
        |call| Box::pin(coming::answer(call)),
    )],
    forms: &[SentForm::new(CustomId::StartsWith(coming::FORM), |call| {
        Box::pin(coming::excuse(call))
    })],
    listeners: &[Listener::to(
        &[EventType::VoiceStateUpdate],
        Intents::GUILD_VOICE_STATES,
        |heard| Box::pin(coming::on_voice(heard)),
    )],
    tasks: &[Task {
        name: "meeting-notifications",
        times: "*/2 * * * *",
        run: |engine| Box::pin(reminders::send_due(engine)),
    }],
    // The assistants of the MCP server ask by these names.
    requests: &[
        Requested {
            name: "meeting_plan",
            run: |request| Box::pin(asked::plan_one(request)),
        },
        Requested {
            name: "meeting_change",
            run: |request| Box::pin(asked::change(request)),
        },
        Requested {
            name: "meeting_erase",
            run: |request| Box::pin(asked::remove(request)),
        },
    ],
    ..Module::of(Some("meetings"))
};
