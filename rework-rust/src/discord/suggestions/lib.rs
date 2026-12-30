//! The suggestions on Discord: proposing one, voting, and `/suggestion-config`. What the
//! dashboard shares is in `guild_suggestions`.
mod configure;
mod propose;
mod vote;

use discord_shared::module::{Command, Component, CustomId, Module, SentForm};

/// As in the registry of the modules.
const SUGGESTIONS: &str = "suggestions";
/// The button that opens the form, posted by `/suggestion-config send-embed`.
const OPEN_FORM: &str = "suggest_form_open";
/// The form of a suggestion.
const FORM: &str = "suggest_form_modal";
/// Then the suggestion and the side: `suggest_vote:{id}:up`.
const VOTE: &str = "suggest_vote:";

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("suggest", |call| Box::pin(propose::from_command(call)))
            .completed_by(|call| Box::pin(propose::complete(call))),
        Command::typed("suggestion-config", |call| {
            Box::pin(configure::configure(call))
        }),
    ],
    registered_prefixes: &[VOTE],
    components: &[
        Component::button(CustomId::StartsWith(VOTE), |call| {
            Box::pin(vote::vote(call))
        }),
        Component::button(CustomId::Is(OPEN_FORM), |call| {
            Box::pin(propose::from_button(call))
        }),
    ],
    forms: &[SentForm::new(CustomId::Is(FORM), |call| {
        Box::pin(propose::from_form(call))
    })],
    ..Module::of(Some(SUGGESTIONS))
};
