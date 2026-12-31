//! The climbs left idle, and the podium of the day.
use runique::prelude::AEngine;

use crate::home::pictures::announce;
use discord_shared::{checks::failures::Failed, server::servers::is_served_here};
use guild_economy::tower::climbs::{idle, podium};

/// Every five minutes: closes the climbs nobody plays any more, and announces the records
/// they hold.
pub async fn settle_idle(engine: &AEngine) -> Result<(), Failed> {
    for record in idle::sweep(engine, is_served_here).await? {
        announce(&engine.db, &record).await;
    }
    Ok(())
}

/// Every quarter of an hour: the podium waits for the last climbs of its day.
pub async fn pay_podiums(engine: &AEngine) -> Result<(), Failed> {
    podium::pay_due(&engine.db, is_served_here).await?;
    Ok(())
}
