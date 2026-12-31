//! The sanctions given on Discord: `/sanction`, the menu of a member, and the forms they
//! open; the case of a member, the notes and nicknames the moderators give, and the messages
//! deleted or edited that `/snipe` shows. What the dashboard shares is in
//! `guild_moderation` and `guild_members`.
//!
//! With them, what the members report, the convocations, and what ends or is asked for with
//! time.
mod by_hand;
pub mod case;
mod command;
mod convocations;
mod deleted;
mod form;
mod giving;
mod history;
mod ink;
mod nickname;
mod notes;
mod recap;
mod reports;
mod rights;
mod scheduled;
mod stopped;
mod told_to_owner;
mod wording;

use case::buttons;
use discord_shared::module::{Command, Component, CustomId, Listener, Module, SentForm, Task};
use twilight_model::gateway::{Intents, event::EventType};

/// As in the registry of the modules.
const SANCTIONS: &str = "sanctions";

const MESSAGES: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("sanction", |call| Box::pin(command::sanction(call)))
            .completed_by(|call| Box::pin(command::completion::complete(call))),
        Command::on_member("Sanction", |call| Box::pin(command::from_menu::pick(call))),
        Command::typed("casier", |call| Box::pin(case::command::casier(call))),
        Command::on_member("View Case File", |call| {
            Box::pin(case::command::from_menu(call))
        }),
        Command::typed("note", |call| Box::pin(notes::note(call))),
        Command::on_member("Moderator note", |call| Box::pin(notes::from_menu(call))),
        Command::typed("nick", |call| Box::pin(nickname::nick(call))),
        Command::typed("snipe", |call| Box::pin(deleted::snipe(call))),
        Command::typed("summon", |call| {
            Box::pin(convocations::command::summon(call))
        }),
        Command::typed("report", |call| Box::pin(reports::form::from_command(call))),
        Command::on_message("Report this message", |call| {
            Box::pin(reports::form::from_message(call))
        }),
        Command::on_member("Report member", |call| {
            Box::pin(reports::form::from_member(call))
        }),
        Command::typed("signal", |call| Box::pin(told_to_owner::from_command(call))),
        Command::on_member("Report this user", |call| {
            Box::pin(told_to_owner::open_form(call))
        }),
        Command::typed("modrecap", |call| Box::pin(recap::show(call))),
    ],
    registered_prefixes: &["sanction_modal:", "sanction:"],
    components: &[
        Component::button(CustomId::StartsWith(history::PAGES), |call| {
            Box::pin(history::use_button(call))
        }),
        // The registry forgets these two: they answer even once the module is off.
        Component::menu(CustomId::StartsWith(form::CHOSEN), |call| {
            Box::pin(form::open_from_menu(call))
        }),
        Component::button(CustomId::StartsWith(form::ASKED), |call| {
            Box::pin(form::open_from_case(call))
        }),
        Component::button(CustomId::StartsWith(buttons::OPEN), |call| {
            Box::pin(buttons::open(call))
        }),
        Component::button(CustomId::StartsWith(buttons::REFRESH), |call| {
            Box::pin(buttons::refresh(call))
        }),
        Component::button(CustomId::StartsWith(buttons::PREVIOUS), |call| {
            Box::pin(buttons::previous(call))
        }),
        Component::button(CustomId::StartsWith(buttons::NEXT), |call| {
            Box::pin(buttons::next(call))
        }),
        Component::button(CustomId::StartsWith(buttons::CLOSE), |call| {
            Box::pin(buttons::close(call))
        }),
        Component::menu(CustomId::StartsWith(buttons::CHOSEN_SECTION), |call| {
            Box::pin(buttons::choose_section(call))
        }),
        Component::button(CustomId::StartsWith(buttons::NOTE), |call| {
            Box::pin(buttons::write_note(call))
        }),
        Component::button(CustomId::StartsWith(buttons::REVOKE), |call| {
            Box::pin(buttons::revoke(call))
        }),
        Component::button(CustomId::StartsWith(case::clearing::BUTTONS), |call| {
            Box::pin(case::clearing::use_button(call))
        }),
        Component::button(CustomId::StartsWith(case::command::PUBLISH), |call| {
            Box::pin(case::command::publish(call))
        }),
        Component::button(CustomId::StartsWith(case::sheet::PUBLISH), |call| {
            Box::pin(case::sheet::publish(call))
        }),
        Component::button(CustomId::Is(deleted::ENABLE), |call| {
            Box::pin(deleted::enable(call))
        }),
        Component::button(
            CustomId::StartsWith(convocations::buttons::PREFIX),
            |call| Box::pin(convocations::buttons::press(call)),
        ),
    ],
    forms: &[
        SentForm::new(CustomId::StartsWith(form::SENT), |call| {
            Box::pin(form::sent::receive(call))
        }),
        SentForm::new(CustomId::StartsWith(notes::SENT), |call| {
            Box::pin(notes::receive(call))
        }),
        SentForm::new(CustomId::StartsWith(convocations::form::SENT), |call| {
            Box::pin(convocations::form::receive(call))
        }),
        // The registry forgets these three: they answer even once the module is off.
        SentForm::new(CustomId::StartsWith(reports::SENT), |call| {
            Box::pin(reports::sent::receive(call))
        }),
        SentForm::new(CustomId::StartsWith(reports::FORMER), |call| {
            Box::pin(reports::sent::receive(call))
        }),
        SentForm::new(CustomId::StartsWith(told_to_owner::SENT), |call| {
            Box::pin(told_to_owner::receive(call))
        }),
    ],
    listeners: &[
        Listener::to(&[EventType::MessageCreate], MESSAGES, |heard| {
            Box::pin(deleted::heard::on_message(heard))
        }),
        Listener::to(&[EventType::MessageUpdate], MESSAGES, |heard| {
            Box::pin(deleted::heard::on_edit(heard))
        }),
        Listener::to(
            &[EventType::MessageDelete],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(deleted::heard::on_deletion(heard)),
        ),
        Listener::to(
            &[EventType::GuildAuditLogEntryCreate],
            Intents::GUILD_MODERATION,
            |heard| Box::pin(by_hand::on_entry(heard)),
        ),
        Listener::to(
            &[EventType::ReactionAdd],
            Intents::GUILD_MESSAGE_REACTIONS,
            |heard| Box::pin(convocations::signs::on_reaction(heard)),
        ),
        Listener::to(
            &[EventType::MessageCreate],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(convocations::signs::on_message(heard)),
        ),
    ],
    tasks: &[
        Task {
            name: "sanctions",
            times: "* * * * *",
            run: |engine| Box::pin(scheduled::end_due(engine)),
        },
        Task {
            name: "convocations",
            times: "* * * * *",
            run: |engine| Box::pin(convocations::expiry::look(engine)),
        },
        Task {
            name: "warn-auto-archive",
            times: "30 5 * * *",
            run: |engine| Box::pin(scheduled::put_old_warnings_away(engine)),
        },
        // Every hour: see `scheduled`.
        Task {
            name: "missing-reports-check",
            times: "0 * * * *",
            run: |engine| Box::pin(scheduled::ask_for_missing_reports(engine)),
        },
    ],
    requests: &[deleted::asked::FORGET],
    ..Module::of(Some(SANCTIONS))
};
