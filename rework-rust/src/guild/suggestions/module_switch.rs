//! Turning the module on or off with its channel, as `/suggestion-config` does.
use runique::prelude::*;

use super::{SUGGESTIONS, overview};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use guild_core::{
    features::{self, Changes},
    modules::switch,
};

/// What the server chose, whatever its plan allows.
pub struct Chosen {
    pub is_on: bool,
    pub channel_id: Option<String>,
}

/// `None` for a server the database doesn't know.
pub async fn read(db: &ADb, guild_id: &str) -> Result<Option<Chosen>, DbErr> {
    let Some((_, lines, _)) = features::of_server_named(db, guild_id).await? else {
        return Ok(None);
    };
    let Some(line) = lines.iter().find(|line| line.key == SUGGESTIONS) else {
        return Ok(None);
    };
    let channel_id = overview::channel(db, guild_id).await?;
    Ok(Some(Chosen {
        is_on: line.enabled,
        channel_id: channel_id.filter(|id| !id.is_empty()),
    }))
}

/// Turns the module on, its suggestions posted in the channel.
pub async fn turn_on(engine: &AEngine, guild_id: &str, channel_id: String) -> Result<(), Failure> {
    turn(engine, guild_id, Some(channel_id)).await
}

/// Turns the module off, and forgets its channel.
pub async fn turn_off(engine: &AEngine, guild_id: &str) -> Result<(), Failure> {
    turn(engine, guild_id, None).await
}

/// The switch comes first: refused, by the plan of the server for one, it leaves the
/// channel as it was.
async fn turn(engine: &AEngine, guild_id: &str, channel_id: Option<String>) -> Result<(), Failure> {
    switch::change(engine, guild_id, SUGGESTIONS, channel_id.is_some()).await?;
    let changes = Changes {
        channel_id: Some(channel_id),
        ..Default::default()
    };
    features::change(&engine.db, guild_id, vec![(SUGGESTIONS, changes)]).await?;
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}
