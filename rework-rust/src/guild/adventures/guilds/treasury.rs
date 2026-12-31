//! The coins the members give to their guild. Each is also a point of experience for it.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;
use sea_query::ExprTrait;

use super::Fellow;
use entities_games::rpg_guild::{Column, Entity};
use guild_progression::{
    characters::give_to_guild_in,
    coins,
    players::{Character, Playing},
    refusals::{Refusal, Stopped},
};

/// Gives `amount` coins to the treasury; the level the guild reached, when it climbed.
pub async fn deposit(player: &impl Playing, amount: i64) -> Result<Option<i32>, Stopped> {
    if amount <= 0 {
        return Err(Refusal::of("rpg_err_amount_invalid", &[]).into());
    }
    let known = player.player().await?;
    let db = player.db();
    let transaction = db.begin().await?;
    let character = known.hold(&transaction).await?;
    if character.rpg_guild_id.is_some() && i64::from(character.balance) < amount {
        return Err(Refusal::of("rpg_err_coins_insufficient", &[]).into());
    }
    let guild = character
        .held_guild(&transaction, "rpg_err_treasury_no_guild")
        .await?;
    let (data_id, user_id) = (player.data_id(), player.user_id());
    if !coins::pay(&transaction, data_id, user_id, amount).await? {
        return Err(Refusal::of("rpg_err_coins_insufficient", &[]).into());
    }
    Entity::update_many()
        .col_expr(
            Column::Treasury,
            // Within the balance, itself an i32.
            Expr::col(Column::Treasury).add(amount as i32),
        )
        .filter(Column::Id.eq(guild.id.as_str()))
        .exec(&transaction)
        .await?;
    let level = give_to_guild_in(&transaction, &guild.id, amount).await?;
    transaction.commit().await?;
    Ok(level.filter(|level| *level > guild.level))
}
