//! The button of a drop.
use runique::prelude::{DateTime, tracing};

use super::CLAIM;
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_drops::falling::{self, Claimer};

pub async fn claim(call: &ComponentCall) -> Result<(), Failed> {
    // Drops only fall on servers.
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    // Paying may take longer than Discord waits.
    call.answer_later_privately().await?;
    let drop_id = call.custom_id.strip_prefix(CLAIM).unwrap_or_default();
    let joined_at = call.member.as_ref().and_then(|member| member.joined_at);
    let joined_at = joined_at.and_then(|at| DateTime::from_timestamp_micros(at.as_micros()));
    let member = Claimer {
        user_id: &call.user_id,
        role_ids: &call.role_ids,
        joined_at: joined_at.map(|at| at.naive_utc()),
    };
    let claimed = falling::claim(&call.engine, guild_id, call.lang, drop_id, &member).await?;
    // The drop is taken: an answer that fails doesn't undo it, and the dashboard shows it.
    if let Err(failure) = call.edit_answer(&Message::text(claimed.told)).await {
        tracing::warn!(%failure, guild_id, drop_id, "ramassage fait, réponse non affichée");
    }
    if let Some(drop) = &claimed.filled {
        falling::close_full(&call.engine, guild_id, drop).await;
    }
    Ok(())
}
