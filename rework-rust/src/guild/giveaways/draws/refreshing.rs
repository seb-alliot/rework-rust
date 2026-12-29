//! The announcements already on Discord, written again once the settings changed.
use runique::prelude::*;

use super::{announcement, look::Settings, write_over};
use entities_community_life::giveaway::Entity;

/// One draw after the other, to stay within what Discord allows.
pub(crate) async fn refresh(engine: &AEngine, guild_id: &str, data_id: &str) -> Result<(), DbErr> {
    let db = &engine.db;
    let open = search!(Entity => GuildId eq data_id, Ended eq false, MessageId not_null)
        .all(db)
        .await?;
    if open.is_empty() {
        return Ok(());
    }
    let settings = Settings::read(engine, guild_id).await?;
    for draw in &open {
        let look = settings.look_of(db, draw).await?;
        write_over(draw, announcement::open(draw, &look)).await;
    }
    Ok(())
}
