//! Who owns a channel, from one owner to the next. The one who leaves is asked who comes
//! next; without an answer, whoever is there claims the channel; and the staff may undo it.
//!
//! A restart forgets the stage a channel is at ([`stages`]), with its timer: the owner is
//! still the one in the database, the button of the panel works, and an old message to claim
//! the channel makes an ordinary claim.
mod change;
mod chosen_by_owner;
mod claim;
mod claim_message;
mod claim_offer;
mod handover;
mod handover_card;
mod notes;
mod stages;
mod transfer;
mod undoing;

use runique::prelude::{AEngine, tokio, tracing};

use discord_shared::voices::voice;
use guild_temp_voice::open;

pub use self::{
    chosen_by_owner::chosen,
    claim::claim,
    handover::offer as owner_left,
    transfer::{from_card, pick, to_chosen},
    undoing::undo,
};
use self::{
    notes::{note, note_in, own, own_with},
    stages::Stage,
};
use crate::{
    around::{Around, now_in_ms},
    turns,
};

pub fn is_there(guild_id: &str, channel_id: &str, member_id: &str) -> bool {
    voice::place_of(guild_id, member_id).as_deref() == Some(channel_id)
}

/// The server for what nobody waits for: a failure is only logged.
async fn around_of(engine: &AEngine, guild_id: &str) -> Option<Around> {
    match Around::read(engine, guild_id).await {
        Ok(around) => around,
        Err(error) => {
            tracing::warn!(%error, guild_id, "propriété du salon vocal : serveur illisible");
            None
        }
    }
}

/// The seconds left to the owner who chooses the next one: only the staff may claim the
/// channel until then. `None` when nobody is choosing.
pub fn seconds_before_claim(channel_id: &str) -> Option<i64> {
    let Some(Stage::Handover { ends_at, .. }) = stages::read(channel_id) else {
        return None;
    };
    // A second begun counts whole.
    Some(Ord::max((ends_at - now_in_ms() + 999).div_euclid(1000), 1))
}

/// Nothing is told of it.
pub fn forget(channel_id: &str) {
    stages::end(channel_id);
}

/// The owner comes back to their channel: nobody is to be chosen any more. Never within its
/// turn. A channel already claimed has another owner, who was there.
pub async fn owner_is_back(engine: &AEngine, guild_id: &str, channel_id: &str, owner_id: &str) {
    let stage = {
        let _turn = turns::wait_for_channel(channel_id).await;
        let is_theirs = open::read(channel_id).is_some_and(|open| open.owner_id == owner_id);
        if !is_theirs || !is_there(guild_id, channel_id, owner_id) {
            return;
        }
        match stages::read(channel_id) {
            None | Some(Stage::Claimed { .. }) => return,
            Some(_) => stages::end(channel_id),
        }
    };
    let Some(what) = stage.as_ref().and_then(told_when_called_off) else {
        return;
    };
    match &stage {
        Some(Stage::Handover {
            card: Some(card), ..
        }) => card.tell_over("handover_owner_back").await,
        Some(Stage::Waiting(message)) => message.sent.remove().await,
        _ => {}
    }
    if let Some(around) = around_of(engine, guild_id).await {
        let why = own(around.lang, "why_back");
        let label = own_with(around.lang, what, &[("why", &why)]);
        note(&around, channel_id, label, Vec::new()).await;
    }
}

/// The channel is no longer on Discord. Within its turn: what is told of it waits for
/// nothing.
pub fn channel_is_gone(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
    category_id: Option<&str>,
) {
    let Some(stage) = stages::end(channel_id) else {
        return;
    };
    let Some(what) = told_when_called_off(&stage) else {
        return;
    };
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    let (channel_id, category_id) = (channel_id.to_string(), category_id.map(str::to_string));
    tokio::spawn(async move {
        // The message to claim it went with the channel.
        if let Stage::Handover {
            card: Some(card), ..
        } = &stage
        {
            card.tell_over("handover_channel_deleted").await;
        }
        if let Some(around) = around_of(&engine, &guild_id).await {
            let why = own(around.lang, "why_deleted");
            let label = own_with(around.lang, what, &[("why", &why)]);
            let category_id = category_id.as_deref();
            note_in(&around, &channel_id, category_id, label, Vec::new()).await;
        }
    });
}

/// `None` when the message to the owner isn't sent yet: nothing was told of their leaving,
/// and [`owner_left`] closes the message itself.
fn told_when_called_off(stage: &Stage) -> Option<&'static str> {
    match stage {
        Stage::Handover { card: None, .. } => None,
        Stage::Handover { .. } => Some("handover_cancelled"),
        Stage::Waiting(_) | Stage::Claimed { .. } => Some("claim_removed"),
    }
}
