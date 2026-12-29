//! The announcements already on Discord, written again once the settings or those who
//! entered changed.
use runique::prelude::*;

use super::{announcement, look::Settings, write_over};
use entities_community_life::giveaway::{Entity, Model};

pub(crate) async fn refresh(engine: &AEngine, guild_id: &str, data_id: &str) -> Result<(), DbErr> {
    let open = search!(Entity => GuildId eq data_id, Ended eq false, MessageId not_null)
        .all(&engine.db)
        .await?;
    rewrite(engine, guild_id, &open).await
}

/// Writes the announcements of the draws of `open` again: one after the other, to stay
/// within what Discord allows.
pub(super) async fn rewrite(engine: &AEngine, guild_id: &str, open: &[Model]) -> Result<(), DbErr> {
    if open.is_empty() {
        return Ok(());
    }
    let db = &engine.db;
    let settings = Settings::read(engine, guild_id).await?;
    for draw in open {
        let look = settings.look_of(db, draw).await?;
        write_over(draw, announcement::open(draw, &look)).await;
    }
    Ok(())
}
