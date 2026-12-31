//! Reading what was typed after a command, or what it was picked on.
use twilight_model::{
    application::interaction::{
        InteractionChannel, InteractionDataResolved, InteractionMember,
        application_command::CommandOptionValue,
    },
    channel::Message,
    guild::Role,
    id::{
        Id,
        marker::{MessageMarker, UserMarker},
    },
    user::User,
};

use super::{CommandCall, shown_name};

/// The member a command is about.
pub struct ChosenMember<'a> {
    pub user: &'a User,
    /// `None` when they aren't on the server.
    pub member: Option<&'a InteractionMember>,
}

impl ChosenMember<'_> {
    /// The name the server sees.
    pub fn shown_name(&self) -> &str {
        let nick = self.member.and_then(|member| member.nick.as_deref());
        shown_name(nick, self.user)
    }
}

/// Each option by its name; `None` when it wasn't given, or is of another type.
impl CommandCall {
    /// The subcommand, after its group if it has one: `["give"]`, `["roles", "add"]`.
    pub fn path(&self) -> Vec<&str> {
        self.innermost().0
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        match self.option(name)? {
            CommandOptionValue::String(text) | CommandOptionValue::Focused(text, _) => Some(text),
            _ => None,
        }
    }

    pub fn integer(&self, name: &str) -> Option<i64> {
        match self.option(name)? {
            CommandOptionValue::Integer(number) => Some(*number),
            _ => None,
        }
    }

    /// A number that may have decimals.
    pub fn number(&self, name: &str) -> Option<f64> {
        match self.option(name)? {
            CommandOptionValue::Number(number) => Some(*number),
            _ => None,
        }
    }

    pub fn boolean(&self, name: &str) -> Option<bool> {
        match self.option(name)? {
            CommandOptionValue::Boolean(is_so) => Some(*is_so),
            _ => None,
        }
    }

    pub fn member(&self, name: &str) -> Option<ChosenMember<'_>> {
        let CommandOptionValue::User(id) = self.option(name)? else {
            return None;
        };
        let resolved = self.resolved()?;
        Some(ChosenMember {
            user: resolved.users.get(id)?,
            member: resolved.members.get(id),
        })
    }

    pub fn channel(&self, name: &str) -> Option<&InteractionChannel> {
        let CommandOptionValue::Channel(id) = self.option(name)? else {
            return None;
        };
        self.resolved()?.channels.get(id)
    }

    pub fn role(&self, name: &str) -> Option<&Role> {
        let CommandOptionValue::Role(id) = self.option(name)? else {
            return None;
        };
        self.resolved()?.roles.get(id)
    }

    /// The option being typed, with its text so far, when completions are asked for.
    pub fn typed(&self) -> Option<(&str, &str)> {
        let (_, options) = self.innermost();
        options.iter().find_map(|option| match &option.value {
            CommandOptionValue::Focused(text, _) => Some((option.name.as_str(), text.as_str())),
            _ => None,
        })
    }

    /// The member whose menu the command was picked in.
    pub fn target_member(&self) -> Option<ChosenMember<'_>> {
        let id: Id<UserMarker> = self.command.target_id?.cast();
        let resolved = self.resolved()?;
        Some(ChosenMember {
            user: resolved.users.get(&id)?,
            member: resolved.members.get(&id),
        })
    }

    /// The message whose menu the command was picked in.
    pub fn target_message(&self) -> Option<&Message> {
        let id: Id<MessageMarker> = self.command.target_id?.cast();
        self.resolved()?.messages.get(&id)
    }

    fn option(&self, name: &str) -> Option<&CommandOptionValue> {
        let (_, options) = self.innermost();
        let option = options.iter().find(|option| option.name == name)?;
        Some(&option.value)
    }

    fn resolved(&self) -> Option<&InteractionDataResolved> {
        self.command.resolved.as_ref()
    }
}
