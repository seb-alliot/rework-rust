//! The threads an automation opens.
use runique::prelude::serde_json::Value;

use super::{LONGEST_NAME, reason, text_in};
use crate::{
    effects::{Around, Refused},
    reading::found::{Place, by_discord, given, given_message, given_place},
};
use base_discord::{
    requests::messages,
    server_content::threads::{NewThread, open_on, open_or_why},
};
use base_writing::sent_values::cut_text;
use guild_workflows::{
    effects::{ActionCall, Outputs},
    values::{ChannelValue, written},
};

const ACTION: &str = "Ouvrir un fil";

const A_DAY_IN_MINUTES: u32 = 1440;

/// Opens a thread on the message given, so that the answers stay by what they are about, or
/// alone in the channel without one.
pub(super) async fn open(around: &Around<'_>, call: ActionCall<'_>) -> Result<Outputs, Refused> {
    let place = given_place(around, given(call.inputs, "channel")).await?;
    let name = text_in(call, "name");
    let name = cut_text(name.trim(), LONGEST_NAME);
    if name.is_empty() {
        return Err(Refused::of(ACTION, "le nom du fil est vide"));
    }
    let thread = NewThread {
        name,
        minutes_before_archive: Some(A_DAY_IN_MINUTES),
        ..NewThread::default()
    };
    let (place, id) = match given(call.inputs, "message") {
        Value::Null => {
            may_hold_threads(&place)?;
            let reason = reason(around).await;
            let id = open_or_why(&place.id, place.kind, &thread, &reason).await?;
            (place, id)
        }
        message => {
            let (place, message) = given_message(around, message, ACTION).await?;
            let is_there = messages::is_there(&place.id, &message.id).await;
            if !is_there.is_ok_and(|is_there| is_there) {
                return Err(Refused::of(ACTION, "le message n'existe plus"));
            }
            may_hold_threads(&place)?;
            let reason = reason(around).await;
            let id = open_on(&place.id, &message.id, &thread, &reason).await;
            (place, id.map_err(by_discord)?)
        }
    };
    let opened = ChannelValue {
        id,
        name: name.to_string(),
        category_name: Some(place.name),
    };
    Ok(Outputs::from_iter([(
        "thread".to_string(),
        written(&opened),
    )]))
}

fn may_hold_threads(place: &Place) -> Result<(), Refused> {
    if place.takes_threads() {
        return Ok(());
    }
    let why = format!("{} n'accepte pas de fil", place.name);
    Err(Refused::of(ACTION, why))
}
