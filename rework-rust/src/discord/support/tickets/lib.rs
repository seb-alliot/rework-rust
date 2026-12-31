//! The tickets on Discord: what members and staff press, write and type there. The life of a
//! ticket, which the dashboard shares, is in `guild_tickets::cycle`.
pub mod answers;
pub mod channels_without_ticket;
mod command;
mod follow_up;
pub mod handling;
mod history;
mod listening;
pub mod opening;
pub mod outside;
mod satisfaction;
pub mod ticket_here;

use discord_shared::module::{Command, Component, CustomId, Module, SentForm, Task};
use follow_up::close_requests;
use guild_tickets::cycle::ending::close_requests::{ACCEPT, KEEP};
use satisfaction::{comments, expiry, marks};

/// As in the registry of the modules.
const TICKETS: &str = "tickets";

pub static MODULE: Module = Module {
    registered_prefixes: &[
        "ticket:",
        "modal:ticket:",
        "satisfaction:",
        "satskip:",
        "satcomment:",
        "satcomment_modal:",
    ],
    commands: &[
        Command::typed("ticket", |call| Box::pin(command::run(call)))
            .completed_by(|call| Box::pin(command::complete(call))),
        Command::typed("kb", |call| Box::pin(outside::articles::post(call)))
            .completed_by(|call| Box::pin(outside::articles::complete(call))),
    ],
    components: &[
        Component::button(CustomId::StartsWith("ticket:open_modal"), |call| {
            Box::pin(opening::buttons::pressed(call))
        }),
        Component::menu(CustomId::Is("ticket:select_type"), |call| {
            Box::pin(opening::buttons::type_chosen(call))
        }),
        Component::button(CustomId::StartsWith("ticket:kbres:"), |call| {
            Box::pin(opening::suggested_articles::solved(call))
        }),
        Component::button(CustomId::StartsWith("ticket:kbopen:"), |call| {
            Box::pin(opening::suggested_articles::still_wanted(call))
        }),
        Component::menu(CustomId::StartsWith("ticket:question:select:"), |call| {
            Box::pin(opening::questions::chosen(call))
        }),
        Component::button(CustomId::StartsWith("ticket:question:radio:"), |call| {
            Box::pin(opening::questions::chosen(call))
        }),
        Component::menu(CustomId::Is("ticket:dm_guild_select"), |call| {
            Box::pin(opening::direct::server_chosen(call))
        }),
        Component::button(CustomId::Is("ticket:history"), |call| {
            Box::pin(history::open(call))
        }),
        Component::button(CustomId::Is("ticket:hist_back"), |call| {
            Box::pin(history::back(call))
        }),
        Component::menu(CustomId::Is("ticket:history_select"), |call| {
            Box::pin(history::show(call))
        }),
        Component::button(CustomId::StartsWith("ticket:hist_reopen:"), |call| {
            Box::pin(history::restore(call))
        }),
        Component::button(CustomId::StartsWith("ticket:hist_delete:"), |call| {
            Box::pin(history::ask_to_erase(call))
        }),
        Component::button(CustomId::StartsWith("ticket:hist_delconf:"), |call| {
            Box::pin(history::erase(call))
        }),
        Component::button(CustomId::StartsWith("ticket:aisolved:"), |call| {
            Box::pin(outside::answer_buttons::solved(call))
        }),
        Component::button(CustomId::StartsWith("ticket:aihuman:"), |call| {
            Box::pin(outside::answer_buttons::human(call))
        }),
        Component::button(CustomId::StartsWith(ACCEPT), |call| {
            Box::pin(close_requests::answer(call))
        }),
        Component::button(CustomId::StartsWith(KEEP), |call| {
            Box::pin(close_requests::answer(call))
        }),
        Component::button(CustomId::StartsWith(marks::PREFIX), |call| {
            Box::pin(marks::give(call))
        }),
        Component::button(CustomId::StartsWith(comments::OPEN), |call| {
            Box::pin(comments::open(call))
        }),
        Component::button(CustomId::StartsWith(comments::SKIP), |call| {
            Box::pin(comments::skip(call))
        }),
        Component::button(CustomId::StartsWith("ticket:claim:"), |call| {
            Box::pin(handling::claim::claim(call))
        }),
        Component::button(CustomId::StartsWith("ticket:approve:"), |call| {
            Box::pin(handling::review::approve(call))
        }),
        Component::button(CustomId::StartsWith("ticket:reject:"), |call| {
            Box::pin(handling::review::ask_why(call))
        }),
        Component::button(CustomId::StartsWith("ticket:info:"), |call| {
            Box::pin(handling::member_info::show(call))
        }),
        Component::button(CustomId::StartsWith("ticket:close:"), |call| {
            Box::pin(handling::close::close(call))
        }),
        Component::button(CustomId::StartsWith("ticket:reopen:"), |call| {
            Box::pin(handling::reopen::reopen(call))
        }),
        Component::button(CustomId::StartsWith("ticket:archive:"), |call| {
            Box::pin(handling::archive::archive(call))
        }),
        Component::button(CustomId::StartsWith("ticket:unarchive:"), |call| {
            Box::pin(handling::archive::unarchive(call))
        }),
        Component::button(CustomId::StartsWith("ticket:lock:"), |call| {
            Box::pin(handling::deletion_lock::ask(call))
        }),
        Component::button(CustomId::StartsWith("ticket:unlock:"), |call| {
            Box::pin(handling::deletion_lock::unlock(call))
        }),
        Component::button(CustomId::StartsWith("ticket:delete:"), |call| {
            Box::pin(handling::delete::delete(call))
        }),
        Component::button(CustomId::StartsWith("ticket:macros:"), |call| {
            Box::pin(handling::macros::show(call))
        }),
        Component::menu(CustomId::StartsWith("ticket:macro_send:"), |call| {
            Box::pin(handling::macros::send(call))
        }),
        Component::button(CustomId::StartsWith("ticket:reply:"), |call| {
            Box::pin(handling::reply::ask(call))
        }),
        Component::button(CustomId::StartsWith("ticket:signature:"), |call| {
            Box::pin(handling::signature::ask(call))
        }),
        Component::button(CustomId::StartsWith("ticket:sendas:"), |call| {
            Box::pin(handling::signature::send_as_other(call))
        }),
    ],
    forms: &[
        // Before the next one, whose prefix it starts with.
        SentForm::new(
            CustomId::StartsWith("modal:ticket:open:dm_direct:"),
            |call| Box::pin(opening::direct::sent(call)),
        ),
        SentForm::new(CustomId::StartsWith("modal:ticket:open"), |call| {
            Box::pin(opening::sent::sent(call))
        }),
        SentForm::new(CustomId::StartsWith("modal:ticket:reply:"), |call| {
            Box::pin(handling::reply::send(call))
        }),
        SentForm::new(CustomId::StartsWith("modal:ticket:signature:"), |call| {
            Box::pin(handling::signature::keep(call))
        }),
        SentForm::new(CustomId::StartsWith("modal:ticket:lock:"), |call| {
            Box::pin(handling::deletion_lock::lock(call))
        }),
        SentForm::new(CustomId::StartsWith("modal:ticket:reject:"), |call| {
            Box::pin(handling::review::reject(call))
        }),
        SentForm::new(CustomId::StartsWith(comments::FORM), |call| {
            Box::pin(comments::receive(call))
        }),
    ],
    tasks: &[
        Task {
            name: "ticket-inactivity",
            times: "*/10 * * * *",
            run: |engine| Box::pin(follow_up::pass(engine)),
        },
        Task {
            name: "satisfaction-prompt-expiry",
            times: "2-59/5 * * * *",
            run: |engine| Box::pin(expiry::catch_up(engine)),
        },
        listening::QUEUE,
    ],
    listeners: &[
        listening::MESSAGES,
        listening::PLACES_REMOVED,
        listening::PLACES_FREED,
        listening::DEPARTURES,
    ],
    requests: &[channels_without_ticket::FORGET, opening::opened::OPENED],
    ..Module::of(Some(TICKETS))
};
