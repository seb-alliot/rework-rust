//! Giving coins and XP to a member, and taking coins back.
use runique::prelude::*;
use runique::sea_orm::{Select, TransactionTrait};

use super::{amount, input, target};
use crate::effects::{Around, Refused};
use entities_games::rpg_profile::{Column, Entity};
use guild_progression::{
    coins,
    levels::xp::{self, Given},
    member_gains,
};
use guild_workflows::{
    effects::{Inputs, Outputs},
    graph::catalog::{MOST_COINS, MOST_XP},
};

pub(super) async fn give_coins(around: &Around<'_>, inputs: &Inputs) -> Result<Outputs, Refused> {
    const ACTION: &str = "Donner des pièces";

    let member = target(around, inputs).await?;
    let coins = amount(input(inputs, "amount"), MOST_COINS, ACTION, "montant")?;
    let (engine, here) = (around.engine, around.here);
    // Turned off since the action was checked.
    if !member_gains::give_coins(engine, here, member.id(), coins).await? {
        return Err(Refused::of(ACTION, "le module Économie est désactivé"));
    }
    let data_id = coins::server_of(&engine.db, here).await;
    let held = balance_of(&data_id, member.id())
        .into_tuple::<i32>()
        .one(&engine.db)
        .await?;
    Ok(balance(held.unwrap_or_default().into()))
}

/// Down to zero for who has less, never to a debt.
pub(super) async fn take_coins(around: &Around<'_>, inputs: &Inputs) -> Result<Outputs, Refused> {
    let member = target(around, inputs).await?;
    let taken = input(inputs, "amount");
    let taken = amount(taken, MOST_COINS, "Retirer des pièces", "montant")?;
    let db = &around.engine.db;
    let data_id = coins::server_of(db, around.here).await;

    let transaction = db.begin().await?;
    // Held until the end: coins gained in between would escape both writes of `take_back`.
    let held = balance_of(&data_id, member.id())
        .lock_exclusive()
        .into_tuple::<i32>()
        .one(&transaction)
        .await?;
    let Some(held) = held else {
        return Ok(balance(0));
    };
    coins::take_back(&transaction, &data_id, member.id(), taken).await?;
    transaction.commit().await?;
    Ok(balance(Ord::max(0, i64::from(held) - taken)))
}

pub(super) async fn give_xp(around: &Around<'_>, inputs: &Inputs) -> Result<(), Refused> {
    let member = target(around, inputs).await?;
    let xp = input(inputs, "amount");
    let xp = amount(xp, MOST_XP, "Donner de l'XP", "quantité d'XP")?;
    let (engine, here) = (around.engine, around.here);
    xp::give(engine, here, member.id(), xp, Given::default()).await?;
    Ok(())
}

fn balance_of(data_id: &str, user_id: &str) -> Select<Entity> {
    search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .column(Column::Balance)
}

fn balance(held: i64) -> Outputs {
    Outputs::from_iter([("balance".to_string(), held.into())])
}
