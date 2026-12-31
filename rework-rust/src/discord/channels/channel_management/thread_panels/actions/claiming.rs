//! Taking over a thread whose owner is gone.
use runique::prelude::{NaiveDateTime, Utc, tracing};

use super::{Asked, Outcome};
use crate::thread_panels::Here;
use base_discord::{
    requests::messages::{self, Page},
    server_content::{server, threads},
};
use base_writing::format::created_at_of_id;
use discord_shared::checks::failures::Failed;
use guild_channels::threads::thread_panels::{
    applied::PanelButton,
    opened::{self, Given},
};

/// Only these last messages are read: an owner silent for longer lets go of the thread.
const MOST_READ: u8 = 100;

pub(super) async fn claim(asked: &Asked<'_>) -> Result<Outcome, Failed> {
    let here = asked.here;
    let member_id = &here.call.user_id;
    if here.is_banned(member_id) {
        return Ok(asked.refuses("Tu es banni de ce fil.", "You are banned from this thread."));
    }
    // The first of two who claim at once gets it.
    if !is_claimable(here, asked.button).await
        || opened::give(&here.call.engine.db, &here.record, member_id).await? != Given::Done
    {
        return Ok(asked.refuses(
            "Le propriétaire est toujours là : tu ne peux pas réclamer ce fil.",
            "The owner is still around: you can’t claim this thread.",
        ));
    }
    let thread_id = here.thread_id;
    if let Err(error) = threads::add_member(thread_id, member_id).await {
        tracing::warn!(%error, thread_id, member_id, "membre non ajouté au fil");
    }
    Ok(Outcome::done(asked.says(
        "Le fil est maintenant à toi.",
        "The thread is now yours.",
    )))
}

/// Whether the owner left the server, or wrote nothing there for as long as the button
/// says. While Discord doesn't answer, the thread stays theirs.
pub async fn is_claimable(here: &Here<'_>, button: Option<&PanelButton>) -> bool {
    let owner_id = &here.record.owner_id;
    let thread_id = here.thread_id;
    match server::ask_member(here.guild_id, owner_id).await {
        Ok(None) => return true,
        Ok(Some(_)) => {}
        Err(error) => {
            tracing::warn!(%error, thread_id, "propriétaire du fil illisible");
            return false;
        }
    }
    let days = button.map_or(0, |button| button.claim_after_days);
    let now = Utc::now().naive_utc();
    let is_recent = |date: NaiveDateTime| now.signed_duration_since(date).num_days() < days;
    if days <= 0 || is_recent(here.record.created_at) {
        return false;
    }
    let last = match messages::history(thread_id, MOST_READ, Page::Latest).await {
        Ok(last) => last,
        Err(error) => {
            tracing::warn!(%error, thread_id, "messages du fil illisibles");
            return false;
        }
    };
    let own = last.iter().find(|message| message.author.id == *owner_id);
    let written_at = own.and_then(|message| created_at_of_id(&message.id));
    !written_at.is_some_and(is_recent)
}
