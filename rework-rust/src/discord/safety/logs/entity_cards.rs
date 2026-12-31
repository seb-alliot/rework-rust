//! The buttons « Rôle », « Salon » and « Emoji » of the journals: they open the cards of
//! `/role info`, `/channel info` and `/emojis info`.
use runique::prelude::*;

use base_discord::requests::messages::Message;
use discord_server_tools::cards;
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};

pub const PREFIX: &str = "logcard:";

const UNAVAILABLE: &str = "Fiche indisponible.";
const GONE: &str = "Cet élément n’existe plus sur le serveur.";

pub async fn show(call: &ComponentCall) -> Result<(), Failed> {
    let asked = call.custom_id.strip_prefix(PREFIX).unwrap_or_default();
    let mut asked = asked.split(':');
    let (Some(guild_id), Some(kind @ ("role" | "channel" | "emoji")), Some(id)) = (
        call.guild_id.as_deref(),
        asked.next(),
        asked.next().filter(|id| !id.is_empty()),
    ) else {
        return call.answer_privately(&Message::text(UNAVAILABLE)).await;
    };
    call.answer_later_privately().await?;

    let card = match kind {
        "role" => cards::of_role(call, guild_id, id).await,
        "channel" => cards::of_channel(call, guild_id, id).await,
        _ => cards::of_emoji(call, guild_id, id).await,
    };
    let message = match card {
        Ok(Some(card)) => Message::embed(card),
        Ok(None) => Message::text(GONE),
        Err(failure) => {
            tracing::warn!(%failure, guild_id, kind, id, "fiche d'un journal illisible");
            Message::text(UNAVAILABLE)
        }
    };
    call.edit_answer(&message).await
}
