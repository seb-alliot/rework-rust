//! An alert of the staff once somebody settled it: its buttons go.
use twilight_model::channel::message::component::{Component, TextDisplay};

use discord_shared::sending::calls::ComponentCall;

/// What the alert then says besides, and its color.
pub struct Decision {
    pub color: u32,
    pub title: String,
    pub text: String,
}

/// Takes the buttons away from the message pressed, and writes the decision under it.
pub async fn settle(call: &ComponentCall, decision: Option<Decision>) {
    call.take_buttons_away(|parts| {
        if let Some(decision) = decision
            && let Some(Component::Container(card)) = parts.first_mut()
        {
            card.accent_color = Some(Some(decision.color));
            card.components.push(Component::TextDisplay(TextDisplay {
                content: format!("**{}**\n{}", decision.title, decision.text),
                id: None,
            }));
        }
    })
    .await;
}
