//! The card the staff got on Discord for a detection: what was decided is added to it,
//! and the buttons that serve no more are taken away.
// Bot: aegisAlerts.ts, `closeAlert`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
};

use base_discord::{Refusal, requests::messages};
use entities_protection::aegis_detection::Model;
use guild_moderation::bot_texts::said;

/// Discord's numbers for the parts of a message.
const BUTTON_ROW: u64 = 1;
const TEXT: u64 = 10;
const CONTAINER: u64 = 17;

/// What becomes of the buttons of the card.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Buttons {
    Gone,
    /// All but the one that lifts the slow mode.
    WithoutSlowMode,
}

/// Adds `decision` to the card; a card out of reach is only logged.
pub(super) async fn close(detection: &Model, decision: &str, buttons: Buttons, lang: Lang) {
    let (Some(channel_id), Some(message_id)) = (
        detection.alert_channel_id.as_deref(),
        detection.alert_message_id.as_deref(),
    ) else {
        return;
    };
    let name = said(lang, "y3_aegis_decision", &[]);
    if let Err(why) = write(channel_id, message_id, (&name, decision), buttons).await {
        let why = why.in_full();
        tracing::warn!(why, channel_id, message_id, "carte AegisAI non mise à jour");
    }
}

async fn write(
    channel_id: &str,
    message_id: &str,
    (name, decision): (&str, &str),
    buttons: Buttons,
) -> Result<(), Refusal> {
    let Some(card) = messages::read(channel_id, message_id).await? else {
        return Ok(());
    };
    let (mut rows, mut parts): (Vec<Value>, Vec<Value>) =
        card.components.into_iter().partition(is_row);
    let mut embeds = card.embeds;
    let holder = parts
        .iter_mut()
        .find(|part| part["type"].as_u64() == Some(CONTAINER))
        .and_then(|part| part["components"].as_array_mut());
    if let Some(texts) = holder {
        // The buttons are in the frame, under the quiet line the decision goes above.
        rows.extend(texts.extract_if(.., |part| is_row(part)));
        let decided = json!({ "type": TEXT, "content": format!("**{name}**\n{decision}") });
        texts.insert(texts.len().saturating_sub(1), decided);
        if buttons == Buttons::WithoutSlowMode {
            texts.extend(rows.drain(..).filter_map(without_slow_mode));
        }
    } else if let Some(embed) = embeds.first_mut() {
        // A card from before the bot wrote containers.
        let field = json!({ "name": name, "value": decision, "inline": false });
        match embed.get_mut("fields").and_then(Value::as_array_mut) {
            Some(fields) => fields.push(field),
            None => embed["fields"] = json!([field]),
        }
    }
    if buttons == Buttons::WithoutSlowMode {
        parts.extend(rows.into_iter().filter_map(without_slow_mode));
    }
    let mut message = json!({ "components": parts });
    if !embeds.is_empty() {
        message["embeds"] = json!(embeds);
    }
    messages::edit_written(channel_id, message_id, message).await
}

fn is_row(part: &Value) -> bool {
    part["type"].as_u64() == Some(BUTTON_ROW)
}

/// The row without the button that lifts the slow mode, `None` once empty.
fn without_slow_mode(mut row: Value) -> Option<Value> {
    let buttons = row.get_mut("components")?.as_array_mut()?;
    buttons.retain(|button| {
        let id = button["custom_id"].as_str().unwrap_or_default();
        !id.starts_with("aegis:unslow:")
    });
    let is_empty = buttons.is_empty();
    (!is_empty).then_some(row)
}
