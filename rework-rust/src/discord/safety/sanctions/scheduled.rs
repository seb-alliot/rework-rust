//! What the module does at set times. The rules are in `guild_moderation`.
// Bot: crons.ts.
use runique::prelude::*;

use base_scheduling::calendar::is_hour_in_paris;
use discord_shared::{checks::failures::Failed, server::servers::is_still_served};
use guild_moderation::{
    applied_sanctions::ends, given_sanctions::old_warnings, written_reports::missing,
};

/// On the clocks of Paris.
const HOUR_OF_REMINDERS: u32 = 12;

/// Every minute: the silences to renew, the bans and the quarantines to lift.
pub async fn end_due(engine: &AEngine) -> Result<(), Failed> {
    let waiting = ends::servers_waiting(&engine.db).await?;
    let mut here = Vec::new();
    for guild_id in &waiting {
        if is_still_served(guild_id).await {
            here.push(guild_id.as_str());
        }
    }
    if !here.is_empty() {
        ends::see_to(&engine.db, &here).await?;
    }
    Ok(())
}

pub async fn ask_for_missing_reports(engine: &AEngine) -> Result<(), Failed> {
    if is_hour_in_paris(HOUR_OF_REMINDERS) {
        missing::chase(&engine.db).await?;
    }
    Ok(())
}

pub async fn put_old_warnings_away(engine: &AEngine) -> Result<(), Failed> {
    old_warnings::erase_deleted(&engine.db).await?;
    old_warnings::archive(&engine.db).await?;
    Ok(())
}
