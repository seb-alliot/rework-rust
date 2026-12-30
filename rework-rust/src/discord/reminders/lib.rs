//! The reminders on Discord: `/reminder` (`/rappel` in the TypeScript code), the buttons
//! that put one off, and what is sent every minute, the calls that start included. No
//! module of the registry has them: nothing turns them off.
mod creation;
mod own_list;
mod planning;
mod sending;
mod snooze;
mod starting_calls;
mod written_time;

use base_discord::requests::messages::Message;
use discord_shared::{
    calls::{Call, CommandCall},
    failures::Failed,
    language::said,
    module::{Command, Component, CustomId, Module, Task},
};
use guild_planning_reminders::repeat::Repeat;
use runique::prelude::{AEngine, Lang};

pub static MODULE: Module = Module {
    commands: &[Command::typed("reminder", |call| Box::pin(reminder(call)))
        .completed_by(|call| Box::pin(complete(call)))],
    components: &[Component::button(
        CustomId::StartsWith(snooze::PREFIX),
        |call| Box::pin(snooze::put_off(call)),
    )],
    tasks: &[Task {
        name: "staff-reminders",
        times: "* * * * *",
        run: |engine| Box::pin(pass(engine)),
    }],
    ..Module::led_by("/reminder")
};

async fn reminder(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return tell(call, said(call.lang, "c6_rappel_guild_only")).await;
    };
    match call.path().as_slice() {
        ["create"] => creation::create(call, guild_id).await,
        ["list"] => own_list::show(call, guild_id).await,
        ["delete"] => own_list::remove(call, guild_id).await,
        _ => Ok(()),
    }
}

async fn complete(call: &CommandCall) -> Result<(), Failed> {
    let (Some(guild_id), Some((option, typed))) = (call.guild_id.as_deref(), call.typed()) else {
        return Ok(());
    };
    let typed = typed.trim();
    let found = match option {
        "planning" => planning::matching(call, guild_id, typed).await,
        "id" => own_list::matching(call, guild_id, typed).await,
        _ => return Ok(()),
    };
    let suggestions = found.unwrap_or_else(|failure| {
        runique::prelude::tracing::error!(%failure, option, "suggestions de rappel en échec");
        Vec::new()
    });
    call.suggest(&suggestions).await
}

/// Neither step holds the other back.
async fn pass(engine: &AEngine) -> Result<(), Failed> {
    let sent = sending::send_due(engine).await;
    starting_calls::announce(engine).await?;
    sent
}

/// Tells the member alone.
async fn tell(call: &Call, text: String) -> Result<(), Failed> {
    call.answer_privately(&Message::text(text)).await
}

/// « · Chaque semaine » after a time; nothing for a reminder that leaves once.
fn rhythm_after(repeat: Option<Repeat>, lang: Lang) -> String {
    repeat.map_or_else(String::new, |repeat| {
        let label = said(lang, &format!("x9_reminder_repeat_{}", repeat.name()));
        format!(" · {label}")
    })
}
