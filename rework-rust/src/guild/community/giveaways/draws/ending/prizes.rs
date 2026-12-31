//! What the winners receive of the game, and the news of each win.
use runique::{prelude::*, sea_orm::TransactionTrait};

use base_bot::told::business_events::{BusinessEvent, announce};
use entities_community_life::giveaway::Model;
use guild_progression::{belongings, characters, coins::server_of, is_running};

const ECONOMY: &str = "economy";

/// Coins, experience and item belong to the economy: without it the winners are named
/// and nothing is paid. What fails for one doesn't hold back the others.
pub(in crate::draws) async fn give_out(
    engine: &AEngine,
    guild_id: &str,
    draw: &Model,
    winners: &[String],
) {
    let pays = is_running(&engine.db, guild_id, ECONOMY).await;
    let pays = pays.unwrap_or_else(|error| {
        tracing::error!(%error, guild_id, giveaway = %draw.id, "lots de giveaway non remis");
        false
    });
    for user_id in winners {
        if pays && let Err(error) = pay(engine, guild_id, draw, user_id).await {
            tracing::error!(%error, guild_id, giveaway = %draw.id, user_id, "lot de giveaway non remis");
        }
        // Said last: what listens finds the prize already there.
        let event = BusinessEvent::GiveawayWinner {
            giveaway_id: draw.id.clone(),
            user_id: user_id.clone(),
            prize: draw.prize.clone(),
            channel_id: draw.channel_id.clone(),
        };
        announce(guild_id, &event);
    }
}

async fn pay(engine: &AEngine, guild_id: &str, draw: &Model, user_id: &str) -> Result<(), DbErr> {
    let db = &engine.db;
    // Not the server of the giveaway: this one may keep its economy for itself.
    let data_id = server_of(db, guild_id).await;
    let data_id = data_id.as_str();
    let coins = i64::from(Ord::max(0, draw.rpg_coins));
    let xp = i64::from(Ord::max(0, draw.rpg_xp));
    if coins > 0 || xp > 0 {
        let transaction = db.begin().await?;
        characters::earn(&transaction, data_id, user_id, coins, xp).await?;
        transaction.commit().await?;
    }
    if let Some(item_id) = draw.rpg_item_id.as_deref()
        && !belongings::give_item(db, data_id, user_id, item_id, 1).await?
    {
        tracing::error!(item_id, user_id, giveaway = %draw.id, "objet du giveaway introuvable");
    }
    Ok(())
}
