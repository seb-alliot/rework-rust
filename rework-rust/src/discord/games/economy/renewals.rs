//! What comes due in the shop, every fifteen minutes: the subscriptions, and the roles
//! bought for a time.
use runique::prelude::*;

use discord_shared::{checks::failures::Failed, server::servers::is_still_served};
use guild_economy::shop::renewals::{servers_due, settle};

/// The rows of a server the bot left wait there, without taking the place of the others.
pub async fn run(engine: &AEngine) -> Result<(), Failed> {
    for guild_id in servers_due(&engine.db).await? {
        if is_still_served(&guild_id).await
            && let Err(error) = settle(engine, &guild_id).await
        {
            tracing::error!(%error, guild_id, "échéances de la boutique illisibles");
        }
    }
    Ok(())
}
