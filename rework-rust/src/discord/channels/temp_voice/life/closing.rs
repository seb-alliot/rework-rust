//! A channel goes: closed once empty, or found gone.
use runique::prelude::{AEngine, tracing};

use base_discord::{DiscordError, server_content::channel_changes::remove};
use discord_shared::{checks::failures::Failed, language::said, voices::voice};
use guild_temp_voice::{open, settings::ModuleSettings};

use super::of_discord;
use crate::{
    actions::write_questions, around::Around, journal, ownership, panel::posting, sub_panels::kept,
    turns,
};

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
    let is_empty =
        || voice::is_known(guild_id) && voice::present_in(guild_id, channel_id).is_empty();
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
    let opened_by = open.as_ref().and_then(|open| open.generator_id.as_deref());
    let category_id = around.category_of(channel_id, opened_by);
    ownership::channel_is_gone(&around.engine, &around.guild_id, channel_id, category_id);
    forget(&around.engine, channel_id).await;
    let gone = Gone {
        channel_id,
        category_id,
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
    forget_panels(channel_id);
    if let Err(error) = open::remove(&engine.db, channel_id).await {
        tracing::error!(%error, channel_id, "ligne du salon vocal temporaire non supprimée");
    }
}

/// What is remembered of its panels, of the questions sent to its owner, and of who comes
/// after them.
pub fn forget_panels(channel_id: &str) {
    posting::forget(channel_id);
    kept::forget_channel(channel_id);
    write_questions::forget_channel(channel_id);
    ownership::forget(channel_id);
}
