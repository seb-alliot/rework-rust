//! The announcements already on Discord, written again once the settings or those who
//! entered changed.
use runique::prelude::*;

use crate::draws::{
    display::{announcement, look::Settings},
    turn_of, write_in_turn,
};
use entities_community_life::giveaway::{Entity, Model};

pub(crate) async fn refresh(engine: &AEngine, guild_id: &str, data_id: &str) -> Result<(), DbErr> {
    let open = search!(Entity => GuildId eq data_id, Ended eq false, MessageId not_null)
        .all(&engine.db)
        .await?;
    rewrite(engine, guild_id, &open).await
}

/// Writes the announcements of the draws of `open` again: one after the other, to stay
/// within what Discord allows. Each is read again at its turn: it may be over by now, and
/// the last to write must know how many entered.
pub(in crate::draws) async fn rewrite(
    engine: &AEngine,
    guild_id: &str,
    open: &[Model],
) -> Result<(), DbErr> {
    if open.is_empty() {
        return Ok(());
    }
    let db = &engine.db;
    let settings = Settings::read(engine, guild_id).await?;
    for draw in open {
        let _turn = turn_of(&draw.id).await;
        let draw = search!(Entity => Id eq draw.id.as_str(), Ended eq false)
            .first(db)
            .await?;
        if let Some(draw) = draw {
            let look = settings.look_of(db, &draw).await?;
            write_in_turn(&draw, announcement::open(&draw, &look)).await;
        }
    }
    Ok(())
}
