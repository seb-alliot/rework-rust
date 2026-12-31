//! An entry chosen in the menu under an embed: its text is shown to who chose it, even where
//! the automations are off.
// Bot: infoMenu.ts, and interactionHandler.ts, `wfinfo:`.
use runique::prelude::DbErr;

use super::sender_of;
use crate::actions::places::embeds::menu_items;
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};

/// Followed by the automation, then by the node that sent the embed.
pub const PREFIX: &str = "wfinfo:";

pub async fn choose(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let text = chosen_text(call, guild_id).await?;
    let text = text.unwrap_or_else(|| said(call.lang, "x2_ih_info_unavailable"));
    call.answer_privately(&Message::text(text)).await
}

/// `None` when the automation, the node or the entry is gone.
async fn chosen_text(call: &ComponentCall, guild_id: &str) -> Result<Option<String>, DbErr> {
    let named = call.custom_id.strip_prefix(PREFIX);
    let Some(sender) = named.and_then(|named| named.split_once(':')) else {
        return Ok(None);
    };
    let place = call
        .values
        .first()
        .and_then(|value| value.parse::<usize>().ok());
    let Some(place) = place else {
        return Ok(None);
    };
    let sender = sender_of(&call.engine, guild_id, sender, &["SendEmbed"]).await?;
    let Some(sender) = sender else {
        return Ok(None);
    };
    let written = sender.setting("infoMenu").as_str().unwrap_or_default();
    let mut items = menu_items(written).into_iter();
    Ok(items.nth(place).map(|item| item.text))
}
