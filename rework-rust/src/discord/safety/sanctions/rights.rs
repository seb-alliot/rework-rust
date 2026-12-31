//! What Discord lets a member do, asked again at each button: the message may have been
//! shown to others.
use twilight_model::guild::Permissions;

use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, screens::embeds, sending::calls::Call};
use guild_moderation::bot_texts::said;

/// Whether who asks has the permissions `needed` there. An administrator has them all.
pub fn has(call: &Call, needed: Permissions) -> bool {
    let own = call.member.as_ref().and_then(|member| member.permissions);
    own.is_some_and(|own| own.contains(Permissions::ADMINISTRATOR) || own.contains(needed))
}

/// Tells who asks, and nobody else, why nothing was done.
pub async fn refuse(call: &Call, why: &str) -> Result<(), Failed> {
    let title = said(call.lang, "mt_error_title", &[]);
    let refusal = embeds::failure(call.lang, &title, said(call.lang, why, &[])).await;
    call.answer_privately(&Message::embed(refusal)).await
}

/// Whether who asks may silence members; tells them when they may not.
pub async fn may_silence(call: &Call) -> Result<bool, Failed> {
    let is_allowed = has(call, Permissions::MODERATE_MEMBERS);
    if !is_allowed {
        refuse(call, "mt_no_permission").await?;
    }
    Ok(is_allowed)
}
