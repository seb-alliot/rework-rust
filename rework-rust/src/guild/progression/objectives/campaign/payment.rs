//! What a step or a chapter pays.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::terms::Reward;
use crate::{
    belongings, characters,
    daily_gains::{self, Gained},
    players::{Playing, rewards::Rewarded},
};

pub(super) async fn pay(player: &impl Playing, reward: &Reward) -> Result<(), DbErr> {
    let (db, data_id, user_id) = (player.db(), player.data_id(), player.user_id());
    let item = match reward.item {
        Some(name) => {
            let item = player.item_named(name).await?;
            if item.is_none() {
                tracing::warn!(data_id, name, "objet de campagne introuvable");
            }
            item
        }
        None => None,
    };
    let transaction = db.begin().await?;
    characters::earn(&transaction, data_id, user_id, reward.coins, reward.xp).await?;
    if let Some(item) = &item {
        belongings::add_item(&transaction, data_id, user_id, &item.id, 1).await?;
    }
    transaction.commit().await?;

    let gained = Gained {
        coins: reward.coins,
        ..Gained::default()
    };
    daily_gains::count(db, player.guild_id(), user_id, gained).await;
    Ok(())
}
