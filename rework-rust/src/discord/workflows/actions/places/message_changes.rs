//! What an automation does of a message already there. A run only keeps what it said when it
//! started: it may be gone since.
use super::text_in;
use crate::{
    effects::{Around, Refused},
    reading::{
        found::{by_discord, given, given_message},
        spoken,
    },
};
use base_discord::{DiscordError, Refusal, requests::messages};
use discord_shared::language::said_with;
use guild_workflows::effects::ActionCall;

/// Removes the message. One already gone, often by its own author, is no failure.
pub(super) async fn remove(around: &Around<'_>, call: ActionCall<'_>) -> Result<(), Refused> {
    const ACTION: &str = "Supprimer un message";

    let message = given(call.inputs, "message");
    let (place, message) = given_message(around, message, ACTION).await?;
    match messages::remove(&place.id, &message.id, "").await {
        Ok(()) => Ok(()),
        Err(DiscordError::Refused(403)) => Err(Refused::of(
            ACTION,
            "le bot n'a pas le droit de le supprimer",
        )),
        Err(error) => Err(by_discord(error)),
    }
}

pub(super) async fn pin(around: &Around<'_>, call: ActionCall<'_>) -> Result<(), Refused> {
    const ACTION: &str = "Épingler un message";

    let message = given(call.inputs, "message");
    let (place, message) = given_message(around, message, ACTION).await?;
    let posted = messages::read(&place.id, &message.id).await.ok().flatten();
    let Some(posted) = posted else {
        return Err(gone(ACTION));
    };
    if posted.pinned {
        return Ok(());
    }
    // A full channel and a missing right look alike: both are named.
    let pinned = messages::pin(&place.id, &message.id, "").await;
    pinned.map_err(|_| {
        let why = "refusé par Discord : salon plein (50 épingles) ou permission « Gérer les messages » manquante";
        Refused::of(ACTION, why)
    })
}

pub(super) async fn react(around: &Around<'_>, call: ActionCall<'_>) -> Result<(), Refused> {
    const ACTION: &str = "Réagir à un message";
    const UNKNOWN_MESSAGE: u32 = 10008;

    let message = given(call.inputs, "message");
    let (place, message) = given_message(around, message, ACTION).await?;
    let emoji = text_in(call, "emoji");
    if emoji.trim().is_empty() {
        return Err(Refused::of(ACTION, "aucun émoji indiqué"));
    }
    match messages::react(&place.id, &message.id, &emoji).await {
        Ok(()) => Ok(()),
        Err(refusal) if refusal.code == Some(UNKNOWN_MESSAGE) => Err(gone(ACTION)),
        Err(refusal) => Err(reaction_refused(around, &emoji, &refusal).await),
    }
}

/// The emoji isn't always the cause: a right, the member or the message may be.
async fn reaction_refused(around: &Around<'_>, emoji: &str, refusal: &Refusal) -> Refused {
    let name = match refusal.code {
        Some(10014) => "wf_react_unknown_emoji",
        Some(50001 | 50013) => "wf_react_missing_permission",
        Some(30010) => "wf_react_limit",
        Some(90001) => "wf_react_blocked",
        _ => "wf_react_refused",
    };
    let code = refusal
        .code
        .map_or("?".to_string(), |code| code.to_string());
    let values = [("emoji", emoji), ("code", code.as_str())];
    Refused(said_with(spoken(around).await, name, &values))
}

fn gone(action: &str) -> Refused {
    Refused::of(action, "le message n'existe plus")
}
