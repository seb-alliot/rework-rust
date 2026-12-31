//! A button pressed, or a menu of a message answered.
use std::ops::Deref;

use twilight_model::{
    application::interaction::{
        InteractionDataResolved, message_component::MessageComponentInteractionData,
    },
    channel::Message,
};

use super::Call;

pub struct ComponentCall {
    pub call: Call,
    /// The name the button or the menu was sent under.
    pub custom_id: String,
    /// What was chosen in the menu: values, or identifiers.
    pub values: Vec<String>,
    /// The members, roles or channels chosen, in full.
    pub resolved: Option<InteractionDataResolved>,
    /// The message it is on.
    pub message: Option<Message>,
}

impl Deref for ComponentCall {
    type Target = Call;

    fn deref(&self) -> &Call {
        &self.call
    }
}

impl ComponentCall {
    pub fn new(
        call: Call,
        used: MessageComponentInteractionData,
        message: Option<Message>,
    ) -> Self {
        Self {
            call,
            custom_id: used.custom_id,
            values: used.values,
            resolved: used.resolved,
            message,
        }
    }
}
