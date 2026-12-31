//! An alert of the staff once somebody settled it: its buttons go.
use runique::prelude::{
    serde_json::{Value, json},
    tracing,
};
use twilight_model::channel::message::{
    MessageFlags,
    component::{Component, TextDisplay},
};

use base_discord::requests::messages::edit_written;
use discord_shared::sending::calls::ComponentCall;

/// What the alert then says besides, and its color.
pub struct Decision {
    pub color: u32,
    pub title: String,
    pub text: String,
}

/// Takes the buttons away from the message pressed, and writes the decision under it. An
/// alert that can't be changed is only logged.
pub async fn settle(call: &ComponentCall, decision: Option<Decision>) {
    let Some(alert) = &call.message else {
        return;
    };
    let parts = alert.components.iter();
    let mut parts: Vec<Component> = parts
        .filter(|part| !matches!(part, Component::ActionRow(_)))
        .cloned()
        .collect();
    if let Some(decision) = decision
        && let Some(Component::Container(card)) = parts.first_mut()
    {
        card.accent_color = Some(Some(decision.color));
        card.components.push(Component::TextDisplay(TextDisplay {
            content: format!("**{}**\n{}", decision.title, decision.text),
            id: None,
        }));
    }
    let (channel_id, message_id) = (alert.channel_id.to_string(), alert.id.to_string());
    let edited = edit_written(&channel_id, &message_id, written(&parts, alert.flags));
    if let Err(refusal) = edited.await {
        let why = refusal.in_full();
        tracing::debug!(why, message_id, "alerte tranchée non mise à jour");
    }
}

fn written(parts: &[Component], flags: Option<MessageFlags>) -> Value {
    // The only flag Discord takes back with an edit: it goes with the containers.
    let flags = flags.unwrap_or(MessageFlags::empty()) & MessageFlags::IS_COMPONENTS_V2;
    json!({ "components": parts, "flags": flags.bits() })
}
