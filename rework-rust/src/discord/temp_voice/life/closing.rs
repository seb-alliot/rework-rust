//! A channel goes: closed once empty, or found gone.
use runique::prelude::{AEngine, tracing};

use base_discord::{DiscordError, server_content::channel_changes::remove};
use discord_shared::{failures::Failed, language::said, voice};
use guild_temp_voice::{open, settings::ModuleSettings};

use super::of_discord;
use crate::{around::Around, journal, turns};

/// What the journal says of a channel that is no longer there.
pub struct Gone<'a> {
    pub channel_id: &'a str,
    pub category_id: Option<&'a str>,
    pub owner_id: Option<&'a str>,
}

pub async fn note(around: &Around, gone: Gone<'_>, why: String) {
    let Gone {
        channel_id,
        category_id,
        owner_id,
    } = gone;
    journal::channel_removed(around, channel_id, category_id, owner_id, why).await;
}

/// Someone left the channel: closes it when nobody is there any more, unless the server
/// keeps its empty channels. Gives whether nothing is left to do of their leaving.
pub async fn close_if_empty(
    engine: &AEngine,
    guild_id: &str,
    channel_id: &str,
) -> Result<bool, Failed> {
    let is_empty = || voice::present_in(guild_id, channel_id).is_empty();
    if !is_empty() {
        return Ok(false);
    }
    let settings = ModuleSettings::read(&engine.db, guild_id).await;
    if !settings.ownership.removes_empty {
        return Ok(false);
    }
    let _turn = turns::wait_for_channel(channel_id).await;
    if !open::is_open(channel_id) {
        return Ok(true);
    }
    // Someone may have come in while the others were served.
    if !is_empty() {
        return Ok(false);
    }
    let around = Around::read(engine, guild_id).await.map_err(of_discord)?;
    let Some(around) = around else {
        return Ok(false);
    };
    let why = said(around.lang, "panel_tempvoice_audit_empty");
    if close(&around, channel_id, why).await {
        tracing::info!(guild_id, channel_id, "salon vocal supprimé car vide");
    }
    Ok(true)
}

/// Removes the channel, within its turn, then forgets it: refused, it stays known, or
/// nothing would ever remove it. Gives whether it is gone.
pub async fn close(around: &Around, channel_id: &str, why: String) -> bool {
    if !is_removed(channel_id, &why).await {
        return false;
    }
    let open = open::read(channel_id);
    forget(&around.engine, channel_id).await;
    let listed = around.server().channel(channel_id);
    let opened_by = open.as_ref().and_then(|open| open.generator_id.as_deref());
    let mut generators = around.generators.iter();
    // One that was made a moment ago may not be listed yet.
    let usual = generators.find(|one| Some(one.channel_id.as_str()) == opened_by);
    let gone = Gone {
        channel_id,
        category_id: match listed {
            Some(channel) => channel.parent_id(),
            None => usual.and_then(|generator| generator.category_id.as_deref()),
        },
        owner_id: open.as_ref().map(|open| open.owner_id.as_str()),
    };
    note(around, gone, why).await;
    true
}

/// Asks Discord to remove it; one that is gone already is no failure.
pub async fn is_removed(channel_id: &str, why: &str) -> bool {
    match remove(channel_id, why).await {
        Ok(()) | Err(DiscordError::Refused(404)) => true,
        Err(error) => {
            tracing::warn!(%error, channel_id, "salon vocal temporaire non supprimé");
            false
        }
    }
}

/// All that is remembered of it, in memory and in the database.
pub async fn forget(engine: &AEngine, channel_id: &str) {
    open::forget(channel_id);
    if let Err(error) = open::remove(&engine.db, channel_id).await {
        tracing::error!(%error, channel_id, "ligne du salon vocal temporaire non supprimée");
    }
}
