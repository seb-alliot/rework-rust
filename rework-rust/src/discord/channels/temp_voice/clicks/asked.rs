//! What was clicked, chosen or sent. The name of a component is read here and nowhere else.
use twilight_model::channel::Message as Shown;

use discord_shared::sending::calls::{Call, ComponentCall, FormCall};

use crate::panel::PREFIX;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum How {
    Button,
    Menu,
    Form,
}

/// `tempvoice:action:member:channel`, the last two when there is one.
pub struct Asked<'a> {
    pub call: &'a Call,
    pub how: How,
    pub custom_id: &'a str,
    pub action: &'a str,
    pub member_id: Option<&'a str>,
    /// The channel of a card that may be answered from elsewhere.
    pub channel_id: Option<&'a str>,
    /// What was chosen in the menu.
    pub values: &'a [String],
    /// What was written in the form, trimmed.
    pub text: &'a str,
    /// The message it comes from.
    pub message: Option<&'a Shown>,
}

/// The only field of the forms.
pub const FIELD: &str = "value";

impl<'a> Asked<'a> {
    pub fn of_component(asked: &'a ComponentCall, how: How) -> Self {
        Self {
            values: &asked.values,
            ..Self::named(&asked.call, how, &asked.custom_id, asked.message.as_ref())
        }
    }

    pub fn of_form(sent: &'a FormCall) -> Self {
        Self {
            text: sent.text(FIELD).unwrap_or_default().trim(),
            ..Self::named(
                &sent.call,
                How::Form,
                &sent.custom_id,
                sent.message.as_ref(),
            )
        }
    }

    fn named(call: &'a Call, how: How, custom_id: &'a str, message: Option<&'a Shown>) -> Self {
        let name = custom_id.strip_prefix(PREFIX).unwrap_or_default();
        let mut parts = name.split(':');
        let action = parts.next().unwrap_or_default();
        let mut given = || parts.next().filter(|id| !id.is_empty());
        Self {
            call,
            how,
            custom_id,
            action,
            member_id: given(),
            channel_id: given(),
            values: &[],
            text: "",
            message,
        }
    }

    /// The first thing chosen, empty for nothing.
    pub fn chosen(&self) -> &'a str {
        self.values.first().map_or("", String::as_str)
    }

    /// Whether it opens a form, which Discord only takes as the very first answer.
    pub fn opens_form(&self) -> bool {
        self.how == How::Button && matches!(self.action, "limit" | "rename" | "status")
    }

    /// Whether it answers the private message about the writing of a member.
    pub fn is_write_question(&self) -> bool {
        matches!(self.action, "ecr_appliquer" | "ecr_garder" | "ecr_jamais")
    }
}
