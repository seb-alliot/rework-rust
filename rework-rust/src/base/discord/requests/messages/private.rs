//! What the bot writes to someone alone.
use reqwest::Method;
use runique::prelude::Serialize;

use super::{
    Message, Sent, checked_id,
    components::{Button, Component, Style},
    post_or_why,
};
use crate::{
    Refusal,
    requests::api::{change_or_why, read},
};
use base_writing::sent_values::cut_text;

/// The names the bot knows the button under.
const ORIGIN: &str = "mpsay_server_origin";
const ADDED_ORIGIN: &str = "mpsay_server_origin_auto";

/// Discord refuses a longer button.
const LONGEST_LABEL: usize = 80;

/// Writes to the member, with a button telling where it comes from (`Envoyé
/// depuis : …`) unless the message already has one; gives its identifier.
pub async fn tell(user_id: &str, mut message: Message, sent_from: &str) -> Result<String, Refusal> {
    #[derive(Serialize)]
    struct With<'a> {
        recipient_id: &'a str,
    }

    let with = With {
        recipient_id: checked_id(user_id)?,
    };
    let opened = change_or_why(Method::POST, "/users/@me/channels", &with, "").await?;
    let conversation: Sent = read(opened).await?;

    let components = message.components.get_or_insert_default();
    let has_origin = components
        .iter()
        .any(|part| part.has_button(ORIGIN) || part.has_button(ADDED_ORIGIN));
    if !has_origin {
        let label = cut_text(sent_from, LONGEST_LABEL);
        let origin = Button::new(Style::Secondary, ADDED_ORIGIN, label).disabled(true);
        components.push(Component::buttons(vec![origin]));
    }
    post_or_why(&conversation.id, &message).await
}
