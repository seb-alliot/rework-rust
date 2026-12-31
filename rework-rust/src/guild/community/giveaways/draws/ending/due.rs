//! The draws whose time has come, on every server.
use runique::prelude::*;

use crate::draws::{ending::closing::end_draw, held_on};
use base_database::db::now;
use base_web::response::Failure;
use entities_community_life::giveaway::{Entity, Model};

/// Ends them, on the servers `is_ours`. Even where the module was turned off since: nothing
/// else would end what was promised there. One that fails doesn't hold back the others, and
/// has its turn again the next time.
pub async fn end_due(engine: &AEngine, is_ours: fn(&str) -> bool) -> Result<(), DbErr> {
    let due = search!(Entity => Ended eq false, EndsAt lte now(), asc EndsAt)
        .all(&engine.db)
        .await?;
    for draw in due {
        let giveaway_id = draw.id.clone();
        if let Err(failure) = end_one(engine, is_ours, draw).await {
            tracing::error!(?failure, giveaway_id, "giveaway non clôturé");
        }
    }
    Ok(())
}

async fn end_one(engine: &AEngine, is_ours: fn(&str) -> bool, draw: Model) -> Result<(), Failure> {
    let guild_id = held_on(&draw).await?;
    if is_ours(&guild_id) {
        end_draw(engine, &guild_id, draw).await?;
    }
    Ok(())
}
