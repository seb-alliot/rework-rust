//! A button pressed: the automations that listen to it run, then its answer is shown to who
//! pressed it.
// Bot: buttonClick.ts and buttons.ts.
use runique::prelude::{serde_json::json, *};

use super::{
    once::{Clicked, run_once},
    sender_of,
};
use crate::{
    WORKFLOWS,
    actions::places::buttons::{self, Button},
    launching::{self, Run},
};
use base_discord::{Refusal, requests::messages::Message};
use discord_shared::{
    checks::failures::Failed, sending::calls::ComponentCall, server::servers::runs,
};

const EVENT: &str = "button:click";
/// Far less than the fifteen minutes Discord lets answer: the member wouldn't know whether
/// their click counted.
const LONGEST_WAIT: Duration = Duration::from_secs(10);

const GONE: &str = "Ce bouton n'est plus disponible.";
const TURNED_OFF: &str = "Les automatisations sont désactivées sur ce serveur.";
const FAILED: &str =
    "Ton clic n'a pas pu être pris en compte. Réessaie plus tard ou préviens le staff.";
const PENDING: &str = "C'est noté, le traitement est en cours.";
const BUSY: &str = "Ton clic précédent est encore en cours de traitement.";

pub async fn press(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    // Before reading anything: Discord waits three seconds.
    call.answer_later_privately().await?;
    if let Err(failure) = answer(call, guild_id).await {
        tracing::error!(custom_id = call.custom_id, %failure, "clic sur un bouton d'automatisation en échec");
        if let Err(failure) = say(call, FAILED).await {
            tracing::warn!(custom_id = call.custom_id, %failure, "échec du clic non annoncé");
        }
    }
    Ok(())
}

async fn answer(call: &ComponentCall, guild_id: &str) -> Result<(), Failed> {
    let Some(button) = pressed(call, guild_id).await? else {
        return say(call, GONE).await;
    };
    if !runs(&call.engine, guild_id, WORKFLOWS).await? {
        return say(call, TURNED_OFF).await;
    }

    let message = call.message.as_ref();
    let message_id = message.map(|message| message.id.to_string());
    let message_id = message_id.unwrap_or_default();
    let name = format!("{message_id}:{}", call.user_id);
    let payload = json!({
        "guildId": guild_id,
        "userId": call.user_id,
        "channelId": call.channel_ids.first(),
        "messageId": message_id,
        "buttonKey": button.key,
        "buttonLabel": button.label,
        "timestamp": Utc::now().timestamp_millis(),
    });
    let (engine, here) = (call.engine.clone(), guild_id.to_string());
    let work = async move { launching::dispatch(&engine, &here, EVENT, payload).await };
    let clicked = run_once(name, work, LONGEST_WAIT).await;

    match told(&clicked, &button.reply) {
        Some(text) => say(call, text).await,
        None => {
            let removed = call.address().remove("@original").await;
            removed.map_err(Refusal::from)?;
            Ok(())
        }
    }
}

/// The button, as its automation now has it.
async fn pressed(call: &ComponentCall, guild_id: &str) -> Result<Option<Button>, DbErr> {
    const SENDERS: [&str; 2] = ["SendMessage", "SendEmbed"];

    let Some(pressed) = buttons::read_custom_id(&call.custom_id) else {
        return Ok(None);
    };
    let sender = (pressed.workflow_id, pressed.node_id);
    let sender = sender_of(&call.engine, guild_id, sender, &SENDERS).await?;
    let Some(sender) = sender else {
        return Ok(None);
    };
    let written = sender.setting("buttons").as_str().unwrap_or_default();
    let mut buttons = buttons::parse(written).into_iter();
    Ok(buttons.find(|button| button.key == pressed.key))
}

/// What the member is told, `None` when there is nothing to say. The `reply` of the button
/// only comes when nothing failed: « You're in! » isn't for who wasn't given the role.
fn told<'a>(clicked: &Clicked, reply: &'a str) -> Option<&'a str> {
    match clicked {
        Clicked::Busy => Some(BUSY),
        Clicked::Pending => Some(PENDING),
        Clicked::Ended(runs) if runs.contains(&Run::Failed) => Some(FAILED),
        Clicked::Ended(_) => Some(reply).filter(|reply| !reply.is_empty()),
    }
}

/// Nobody is notified.
async fn say(call: &ComponentCall, text: &str) -> Result<(), Failed> {
    call.edit_answer(&Message::text(text)).await
}
