//! « It was a mistake »: the button that ends a delay without a sanction. It says who it
//! is for, and those posted by the TypeScript bot have the same name.
use runique::prelude::tracing;

use super::{MISTAKE, caught::key_of, graces, remove};
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};

pub async fn forgive(call: &ComponentCall) -> Result<(), Failed> {
    let answer = |key: &str| Message::text(said(call.lang, key));
    let user_id = call.custom_id.strip_prefix(MISTAKE);
    let guild_id = call.guild_id.as_deref();
    let Some(guild_id) = guild_id.filter(|_| user_id == Some(call.user_id.as_str())) else {
        let answer = answer("x1_honeypot_not_yours");
        return call.answer_privately(&answer).await;
    };
    if !is_forgiven(call, &key_of(guild_id, &call.user_id)).await {
        let answer = answer("x1_honeypot_too_late");
        return call.answer_privately(&answer).await;
    }
    let answered = call.answer_privately(&answer("x1_honeypot_noted")).await;
    if let Some(notice) = &call.message {
        remove(&notice.channel_id.to_string(), &notice.id.to_string()).await;
    }
    answered
}

/// Whether the click came in time.
async fn is_forgiven(call: &ComponentCall, key: &str) -> bool {
    let was_waiting = graces::is_waiting(key);
    match graces::take(&call.engine, key, None).await {
        Ok(grace) => grace.is_some(),
        // Out of reach, the delay is forgotten here: nothing happens at its end.
        Err(failure) => {
            tracing::error!(%failure, key, "délai du salon piège non retiré");
            graces::forget(key) || was_waiting
        }
    }
}
