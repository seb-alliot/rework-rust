//! The commands that belong to no module.
mod admin;
mod clear;
mod config;
mod dashboard;
mod devutils;
mod epoch;
mod help;
mod info;
mod languages;
mod ping;
mod privacy;
mod say;
mod status;

use discord_shared::module::{Command, Component, CustomId, Module, SentForm};

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("admin", |call| Box::pin(admin::run(call)))
            .completed_by(|call| Box::pin(admin::complete(call))),
        Command::typed("clear", |call| Box::pin(clear::clear(call))),
        Command::typed("config", |call| Box::pin(config::show(call))),
        Command::typed("dashboard", |call| Box::pin(dashboard::show(call))),
        Command::typed("devutils", |call| Box::pin(devutils::run(call))),
        Command::typed("epoch", |call| Box::pin(epoch::convert(call))),
        Command::typed("help", |call| Box::pin(help::show(call)))
            .completed_by(|call| Box::pin(help::complete(call))),
        Command::typed("info", |call| Box::pin(info::show(call))),
        Command::typed("languages", |call| Box::pin(languages::run(call))),
        Command::typed("ping", |call| Box::pin(ping::ping(call))),
        Command::typed("privacy", |call| Box::pin(privacy::show(call))),
        Command::typed("say", |call| Box::pin(say::say(call))),
        Command::typed("status", |call| Box::pin(status::check(call))),
    ],
    components: &[
        Component::button(CustomId::Is(help::HOME), |call| {
            Box::pin(help::go_home(call))
        }),
        Component::button(CustomId::Is(help::SEARCH), |call| {
            Box::pin(help::ask_what(call))
        }),
        Component::button(CustomId::StartsWith(help::PREVIOUS), |call| {
            Box::pin(help::turn(call))
        }),
        Component::button(CustomId::StartsWith(help::NEXT), |call| {
            Box::pin(help::turn(call))
        }),
        Component::menu(CustomId::Is(help::CATEGORY_MENU), |call| {
            Box::pin(help::choose(call))
        }),
        Component::menu(CustomId::Is(help::COMMAND_MENU), |call| {
            Box::pin(help::choose(call))
        }),
    ],
    forms: &[SentForm::new(CustomId::Is(help::SEARCH_FORM), |call| {
        Box::pin(help::search(call))
    })],
    ..Module::of(None)
};
