//! What the automations do at set times: going on after a wait, starting those on a schedule
//! or after some days, taking back the roles given for a time, erasing the old journal.
// Bot: workflowService.ts, memberDays.ts, temporaryRoles.ts, called from crons.ts.
mod interrupted;
pub mod member_days;
pub mod pruned;
pub mod resumed;
pub mod scheduled;
mod server_clock;
pub mod temporary_roles;

use runique::prelude::{AEngine, DbErr};

use crate::WORKFLOWS;
use discord_shared::server::servers::{is_still_served, runs};

/// Whether this bot serves the server, and the automations are on there.
async fn is_running(engine: &AEngine, guild_id: &str) -> Result<bool, DbErr> {
    Ok(is_still_served(guild_id).await && runs(engine, guild_id, WORKFLOWS).await?)
}

/// Those of `guild_ids` this bot serves: what is due elsewhere doesn't take the place of
/// what is due here.
async fn served_among(guild_ids: Vec<String>) -> Vec<String> {
    let mut served = Vec::with_capacity(guild_ids.len());
    for guild_id in guild_ids {
        if is_still_served(&guild_id).await {
            served.push(guild_id);
        }
    }
    served
}
