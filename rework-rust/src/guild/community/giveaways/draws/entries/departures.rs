//! Who leaves the server leaves its open draws: they could win a prize they can't receive.
use runique::{
    prelude::*,
    sea_orm::{Select, TransactionTrait},
};

use crate::draws::{
    entries::{
        blocked_members::holds,
        entrants::{tell_of, without},
    },
    held_on,
};
use base_database::data_server::data_server;
use entities_community_life::giveaway::{Column, Entity};

/// The open draws the member entered.
fn entered(data_id: &str, user_id: &str) -> Select<Entity> {
    search!(Entity => GuildId eq data_id, Ended eq false, asc Id)
        .into_select()
        .filter(holds(Column::Participants, user_id))
}

/// Takes the member out of the open draws of the server, and gives how many they were in.
pub async fn leave_draws(engine: &AEngine, guild_id: &str, user_id: &str) -> Result<usize, DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let mut held_here = Vec::new();
    for draw in entered(&data_id, user_id).all(db).await? {
        // A network keeps the draws of its servers together: the member only left one.
        let server = held_on(&draw).await.unwrap_or_else(|error| {
            tracing::warn!(%error, giveaway = %draw.id, "serveur du giveaway non lu");
            draw.guild_id.clone()
        });
        if server == guild_id {
            held_here.push(draw.id);
        }
    }
    if held_here.is_empty() {
        return Ok(0);
    }

    let transaction = db.begin().await?;
    let draws = entered(&data_id, user_id)
        .filter(Column::Id.is_in(held_here))
        .lock_exclusive()
        .all(&transaction)
        .await?;
    let mut left = Vec::with_capacity(draws.len());
    for draw in draws {
        left.extend(without(&transaction, draw, user_id).await?);
    }
    transaction.commit().await?;
    let count = left.len();
    tell_of(engine, guild_id, left);
    Ok(count)
}
