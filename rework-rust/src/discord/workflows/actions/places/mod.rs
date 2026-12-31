//! The actions on messages, channels and threads.
// Bot: workflow/effects.ts, `runAction`.
pub mod buttons;
mod channels;
pub mod embeds;
mod kept_message;
mod message_changes;
mod messages;
mod threads;

use runique::prelude::serde_json::Value;

use crate::{
    effects::{Around, Refused},
    reading::{found::given, spoken},
};
use base_writing::sent_values::cut_text;
use discord_shared::language::said;
use guild_workflows::{
    effects::{ActionCall, Outputs},
    values::as_text,
};

/// Discord refuses a longer message.
const LONGEST_MESSAGE: usize = 2000;

/// The longest name of a channel or of a thread.
const LONGEST_NAME: usize = 100;

/// Does the action, already checked, and gives what its ports are worth.
pub async fn run(around: &Around<'_>, call: ActionCall<'_>) -> Result<Outputs, Refused> {
    match call.kind {
        "SendMessage" => messages::send(around, call).await?,
        "SendEmbed" => messages::send_embed(around, call).await?,
        "SendDM" => messages::tell_member(around, call).await?,
        "ReplyToMessage" => messages::answer(around, call).await?,
        "SendLogMessage" => messages::write_in_logs(around, call).await?,
        "KeepMessage" => return kept_message::keep(around, call).await,
        "DeleteMessage" => message_changes::remove(around, call).await?,
        "PinMessage" => message_changes::pin(around, call).await?,
        "AddReaction" => message_changes::react(around, call).await?,
        "LockChannel" => channels::set_lock(around, call, true).await?,
        "UnlockChannel" => channels::set_lock(around, call, false).await?,
        "SetSlowmode" => channels::slow_down(around, call).await?,
        "RenameChannel" => channels::rename(around, call).await?,
        "CreateThread" => return threads::open(around, call).await,
        unknown => return Err(Refused::of(unknown, "action inconnue")),
    }
    Ok(Outputs::new())
}

/// What comes in the port `port`, as text.
fn text_in(call: ActionCall<'_>, port: &str) -> String {
    as_text(given(call.inputs, port))
}

/// The text of a message, which can't be empty.
fn content_in(call: ActionCall<'_>, action: &str) -> Result<String, Refused> {
    let text = text_in(call, "text");
    match cut_text(text.trim(), LONGEST_MESSAGE) {
        "" => Err(Refused::of(action, "le texte est vide")),
        text => Ok(text.to_string()),
    }
}

/// What is set in the node itself.
fn setting<'a>(call: ActionCall<'a>, key: &str) -> &'a Value {
    call.config.get(key).unwrap_or(&Value::Null)
}

/// Why the bot acts, in the server's own journal.
async fn reason(around: &Around<'_>) -> String {
    said(spoken(around).await, "x6_wf_automation")
}
