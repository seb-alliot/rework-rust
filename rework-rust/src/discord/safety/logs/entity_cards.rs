//! The buttons « Rôle », « Salon » and « Emoji » of the journals (`logEntityCards.ts`). The
//! cards are those of `/role info`, `/channel info` and `/emojis info`, which the TypeScript
//! bot still has: it is asked for them.
use runique::prelude::*;
use twilight_model::guild::Permissions;

use base_bot::told::logs::{EntityCard, entity_card};
use base_discord::requests::messages::{Embed, Message};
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

    // Who gives the roles sees more of them.
    let permissions = call.member.as_ref().and_then(|member| member.permissions);
    let is_moderator = permissions
        .is_some_and(|may| may.intersects(Permissions::ADMINISTRATOR | Permissions::MANAGE_ROLES));
    let asked = EntityCard {
        guild_id,
        kind,
        id,
        user_id: &call.user_id,
        is_moderator,
        locale: call.lang.code(),
    };
    let message = match entity_card(&asked).await {
        Ok(Some(card)) => Message::embed(Embed {
            title: card.title,
            description: card.description,
            color: card.color,
            fields: card.fields,
            footer: card.footer,
            thumbnail: card.thumbnail,
            ..Embed::default()
        }),
        Ok(None) => Message::text(GONE),
        Err(why) => {
            tracing::warn!(why, guild_id, kind, id, "fiche d'un journal non reçue");
            Message::text(UNAVAILABLE)
        }
    };
    call.edit_answer(&message).await
}
