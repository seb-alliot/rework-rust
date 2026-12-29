//! XP and coins given together, and taken back when what earned them is called
//! off: a thank-you, a suggestion.
use runique::prelude::*;

use crate::{
    coins,
    daily_gains::{self, Gained},
    is_running,
    levels::xp::{self, Given},
};
use base_database::data_server::data_server;

const ECONOMY: &str = "economy";

#[derive(Clone, Copy, Default)]
pub struct Gains {
    pub xp: i64,
    pub coins: i64,
}

/// Gives each gain whose module runs, and says what was really given: that is
/// what [`take_back`] takes later. One that fails doesn't hold the other back.
pub async fn give(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    asked: Gains,
    channel_id: Option<&str>,
) -> Gains {
    let mut given = Gains::default();
    if asked.xp > 0 {
        let how = Given {
            channel_id,
            ..Given::default()
        };
        match xp::give(engine, guild_id, user_id, asked.xp, how).await {
            Ok(Some(_)) => given.xp = asked.xp,
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, guild_id, user_id, "XP non versée"),
        }
    }
    if asked.coins > 0 {
        match give_coins(engine, guild_id, user_id, asked.coins).await {
            Ok(true) => given.coins = asked.coins,
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, guild_id, user_id, "pièces non versées"),
        }
    }
    given
}

/// Gives coins the member gained; `false` on a server without economy.
pub async fn give_coins(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    amount: i64,
) -> Result<bool, DbErr> {
    let db = &engine.db;
    if amount <= 0 || !is_running(db, guild_id, ECONOMY).await? {
        return Ok(false);
    }
    let data_id = data_server(db, guild_id).await;
    coins::give(db, &data_id, user_id, amount).await?;
    let gained = Gained {
        coins: amount,
        ..Gained::default()
    };
    daily_gains::count(db, guild_id, user_id, gained).await;
    Ok(true)
}

/// Takes back what was given, even once the modules are off. Coins already
/// spent make no debt.
pub async fn take_back(engine: &AEngine, guild_id: &str, user_id: &str, given: Gains) {
    if given.xp > 0
        && let Err(error) = xp::take(engine, guild_id, user_id, given.xp).await
    {
        tracing::warn!(%error, guild_id, user_id, "XP non reprise");
    }
    if given.coins > 0 {
        let data_id = data_server(&engine.db, guild_id).await;
        if let Err(error) = coins::take_back(&engine.db, &data_id, user_id, given.coins).await {
            tracing::warn!(%error, guild_id, user_id, "pièces non reprises");
        }
    }
}
