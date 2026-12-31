//! A button pressed, or a menu of a message answered.
use std::ops::Deref;

use runique::prelude::{serde_json::json, tracing};
use twilight_model::{
    application::interaction::{
        InteractionDataResolved, message_component::MessageComponentInteractionData,
    },
    channel::{
        Message,
        message::{MessageFlags, component::Component},
    },
};

use super::Call;
use crate::checks::failures::Failed;
use base_discord::requests::messages::{Message as Written, edit_written};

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

    /// Writes what was decided over the message pressed, which has no button any more.
    pub async fn settle(&self, decided: String) -> Result<(), Failed> {
        self.update(Written::text(decided).with_components(Vec::new()))
            .await
    }

    /// Takes the buttons away from the message pressed, once `rewrite` changed what is left
    /// of it. A message that can't be changed is only logged.
    pub async fn take_buttons_away(&self, rewrite: impl FnOnce(&mut Vec<Component>)) {
        let Some(message) = &self.message else {
            return;
        };
        let parts = message.components.iter();
        let mut parts: Vec<Component> = parts
            .filter(|part| !matches!(part, Component::ActionRow(_)))
            .cloned()
            .collect();
        rewrite(&mut parts);
        // The only flag Discord takes back with an edit: it goes with the containers.
        let flags = message.flags.unwrap_or(MessageFlags::empty()) & MessageFlags::IS_COMPONENTS_V2;
        let edited = json!({ "components": parts, "flags": flags.bits() });
        let (channel_id, message_id) = (message.channel_id.to_string(), message.id.to_string());
        if let Err(refusal) = edit_written(&channel_id, &message_id, edited).await {
            let why = refusal.in_full();
            tracing::warn!(why, channel_id, message_id, "boutons du message restés");
        }
    }

    /// Whether one of the accounts `chosen` in the menu is a bot.
    pub fn has_bot_among(&self, chosen: &[String]) -> bool {
        super::has_bot_among(self.resolved.as_ref(), chosen)
    }
}
