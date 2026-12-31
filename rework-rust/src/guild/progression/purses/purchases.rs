//! What is paid in coins: an item, a craft, a forge, a class, a guild.
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};

use crate::{
    coins,
    players::{Character, Playing},
    refusals::{Refusal, Stopped},
};
use entities_games::rpg_profile::Model as Player;

/// What was bought, and what is left.
pub struct Bought<D> {
    pub delivered: D,
    pub price: i32,
    pub balance: i32,
}

/// A purchase writes its price, what it checks and what it delivers; the coins are taken
/// the same way for all, while the character is held: nothing is delivered unpaid, nor
/// paid undelivered.
pub trait Purchase: Sync {
    type Delivered: Send;

    /// 0 when something else than coins pays, a voucher taken in `deliver` say.
    fn price(&self, player: &Player) -> i32;

    fn too_poor(&self, balance: i32, price: i32) -> Refusal;

    /// What must still hold once the character can't change any more.
    fn check(
        &self,
        _transaction: &DatabaseTransaction,
        _player: &Player,
    ) -> impl Future<Output = Result<(), Stopped>> + Send {
        async { Ok(()) }
    }

    /// Gives what was bought: a refusal gives the coins back. `player` is as before the
    /// payment.
    fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> impl Future<Output = Result<Self::Delivered, Stopped>> + Send;

    fn buy(
        &self,
        buyer: &impl Playing,
    ) -> impl Future<Output = Result<Bought<Self::Delivered>, Stopped>> + Send {
        async move {
            let known = buyer.player().await?;
            let transaction = buyer.db().begin().await?;
            let player = known.hold(&transaction).await?;
            self.check(&transaction, &player).await?;
            let price = Ord::max(0, self.price(&player));
            if price > 0 {
                let (data_id, user_id) = (buyer.data_id(), buyer.user_id());
                let asked = i64::from(price);
                if !coins::pay(&transaction, data_id, user_id, asked).await? {
                    return Err(self.too_poor(player.balance, price).into());
                }
            }
            let delivered = self.deliver(&transaction, &player).await?;
            transaction.commit().await?;
            Ok(Bought {
                delivered,
                price,
                balance: player.balance - price,
            })
        }
    }
}
