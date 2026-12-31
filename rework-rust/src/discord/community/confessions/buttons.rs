//! The buttons and the actions of the menus that need no form.
use runique::prelude::tracing;

use super::{
    is_moderator, place_of, target_in,
    texts::{removal, tell, tell_later},
};
use base_discord::requests::messages;
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_confessions::posts::{self, Decision};

/// Its author, and who manages the messages, may remove it.
pub async fn remove(call: &ComponentCall, prefix: &str) -> Result<(), Failed> {
    let target = target_in(&call.custom_id, prefix);
    let (Some(guild_id), Some(target)) = (&call.guild_id, target) else {
        return Ok(());
    };
    if !is_moderator(call) {
        let found = posts::find(&call.engine.db, guild_id, &target).await?;
        if !found.is_some_and(|found| found.author_id() == call.user_id) {
            return tell(call, "conf_err_not_yours").await;
        }
    }
    call.answer_later_privately().await?;
    let outcome = posts::remove(place_of(call, guild_id), &target, &call.user_id).await?;
    tell_later(call, removal(&outcome)).await
}

/// Opens or closes the replies, for the author alone.
pub async fn switch_replies(
    call: &ComponentCall,
    prefix: &str,
    is_open: bool,
) -> Result<(), Failed> {
    let target = target_in(&call.custom_id, prefix);
    let (Some(guild_id), Some(target)) = (&call.guild_id, target) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let place = place_of(call, guild_id);
    let is_done = posts::set_replies_open(place, &target.id, &call.user_id, is_open).await?;
    let told = match (is_done, is_open) {
        (false, _) => "conf_err_not_yours",
        (true, true) => "conf_replies_opened",
        (true, false) => "conf_replies_closed",
    };
    tell_later(call, told).await
}

/// Accepts or refuses a confession that waits, then writes its line in the log again.
pub async fn decide(call: &ComponentCall, prefix: &str, is_accepted: bool) -> Result<(), Failed> {
    let target = target_in(&call.custom_id, prefix);
    let (Some(guild_id), Some(target)) = (&call.guild_id, target) else {
        return Ok(());
    };
    if !is_moderator(call) {
        return tell(call, "conf_err_staff_only").await;
    }
    call.answer_later_privately().await?;
    let line = call.message.as_ref();
    let line = line.map(|line| (line.channel_id.to_string(), line.id.to_string()));
    let log_id = line.as_ref().map(|(channel_id, _)| channel_id.as_str());
    let place = place_of(call, guild_id);
    let decision = posts::review(place, &target.id, is_accepted, &call.user_id, log_id).await?;
    let told = match &decision {
        Decision::Taken(_) if is_accepted => "conf_review_approved",
        Decision::Taken(_) => "conf_review_refused",
        Decision::AlreadyTaken => "conf_review_already",
        Decision::NotPosted => "conf_err_send_failed",
    };
    tell_later(call, told).await?;
    if let (Decision::Taken(entry), Some((channel_id, message_id))) = (decision, line)
        && let Err(error) = messages::edit(&channel_id, &message_id, &entry).await
    {
        tracing::warn!(%error, guild_id, "journal d'une confession non mis à jour");
    }
    Ok(())
}
