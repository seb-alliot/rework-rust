//! A command typed, or picked in the menu of a member or of a message.
use std::ops::Deref;

use twilight_model::application::interaction::application_command::{
    CommandData, CommandDataOption, CommandOptionValue,
};

use super::Call;

const LONGEST_LABEL: usize = 100;

pub struct CommandCall {
    pub call: Call,
    pub command: CommandData,
}

impl Deref for CommandCall {
    type Target = Call;

    fn deref(&self) -> &Call {
        &self.call
    }
}

impl CommandCall {
    pub fn new(call: Call, command: CommandData) -> Self {
        Self { call, command }
    }

    /// The group and the subcommand typed, whichever there are, and their options.
    pub(super) fn innermost(&self) -> (Vec<&str>, &[CommandDataOption]) {
        let mut path = Vec::new();
        let mut options = self.command.options.as_slice();
        while let [option] = options
            && let CommandOptionValue::SubCommand(inside)
            | CommandOptionValue::SubCommandGroup(inside) = &option.value
        {
            path.push(option.name.as_str());
            options = inside;
        }
        (path, options)
    }

    /// The command with its group and its subcommand: `ticket open`.
    pub fn label(&self) -> String {
        let (path, _) = self.innermost();
        let mut words = vec![self.command.name.as_str()];
        words.extend(path);
        words.join(" ").chars().take(LONGEST_LABEL).collect()
    }

    /// What was typed after the command, for the journal; empty when nothing was.
    pub fn arguments(&self) -> String {
        listed(&self.command.options, " | ")
    }
}

fn listed(options: &[CommandDataOption], between: &str) -> String {
    let options: Vec<String> = options.iter().map(written).collect();
    options.join(between)
}

fn written(option: &CommandDataOption) -> String {
    let name = &option.name;
    let value = match &option.value {
        CommandOptionValue::SubCommand(inside) | CommandOptionValue::SubCommandGroup(inside) => {
            return format!("{name} ({})", listed(inside, ", "));
        }
        CommandOptionValue::Attachment(id) => id.to_string(),
        CommandOptionValue::Boolean(value) => value.to_string(),
        CommandOptionValue::Channel(id) => id.to_string(),
        CommandOptionValue::Focused(value, _) | CommandOptionValue::String(value) => value.clone(),
        CommandOptionValue::Integer(value) => value.to_string(),
        CommandOptionValue::Mentionable(id) => id.to_string(),
        CommandOptionValue::Number(value) => value.to_string(),
        CommandOptionValue::Role(id) => id.to_string(),
        CommandOptionValue::User(id) => id.to_string(),
    };
    format!("{name}: {value}")
}
