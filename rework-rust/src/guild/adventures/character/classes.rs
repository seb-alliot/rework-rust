//! Choosing a class: the first one is free, the next ones are paid, in coins or with a
//! voucher.
use runique::prelude::*;
use runique::sea_orm::{ActiveValue::Unchanged, DatabaseTransaction};

use super::skill_tree::Learnt;
use entities_games::rpg_profile::{ActiveModel, Model as Player};
use guild_progression::{
    players::Playing,
    purses::purchases::Purchase,
    refusals::{Refusal, Stopped},
};
use guild_rpg::fighters::classes::{Class, class};

/// A class just taken.
pub struct Chosen {
    pub class: &'static Class,
    pub price: i32,
    /// Whether a voucher paid for it.
    pub with_voucher: bool,
    /// The points of the tree given back: its branches belong to the class left.
    pub points_back: i32,
}

struct Change {
    class: &'static Class,
    /// The level the classes open at.
    opens_at: i32,
    price: i32,
}

/// The voucher goes first: it was bought for this.
const fn has_voucher(player: &Player) -> bool {
    player.class_name.is_some() && player.reclass_vouchers > 0
}

impl Purchase for Change {
    /// Whether a voucher paid, and the points given back.
    type Delivered = (bool, i32);

    fn price(&self, player: &Player) -> i32 {
        if player.class_name.is_none() || has_voucher(player) {
            0
        } else {
            self.price
        }
    }

    fn too_poor(&self, balance: i32, price: i32) -> Refusal {
        let values = [("cost", i64::from(price)), ("balance", i64::from(balance))];
        Refusal::counting("rpg_err_reclass_cost", &values)
    }

    async fn check(&self, _: &DatabaseTransaction, player: &Player) -> Result<(), Stopped> {
        if player.level < self.opens_at {
            let levels = [
                ("level", i64::from(self.opens_at)),
                ("current", i64::from(player.level)),
            ];
            return Err(Refusal::counting("rpg_err_class_locked", &levels).into());
        }
        if player.class_name.as_deref() == Some(self.class.id) {
            return Err(Refusal::of("rpg_err_class_same", &[]).into());
        }
        Ok(())
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(bool, i32), Stopped> {
        let with_voucher = has_voucher(player);
        let row = ActiveModel {
            id: Unchanged(player.id.clone()),
            class_name: Set(Some(self.class.id.to_string())),
            reclass_vouchers: Set(player.reclass_vouchers - i32::from(with_voucher)),
            ..Default::default()
        };
        row.update(transaction).await?;
        let points_back = if player.class_name.is_some() {
            let learnt = Learnt::by(transaction, player).await?;
            learnt.give_back(transaction, player).await?
        } else {
            0
        };
        Ok((with_voucher, points_back))
    }
}

pub async fn choose(player: &impl Playing, class_id: &str) -> Result<Chosen, Stopped> {
    let Some(class) = class(Some(class_id)) else {
        return Err(Refusal::of("rpg_err_class_unknown", &[]).into());
    };
    let change = Change {
        class,
        opens_at: player.rule("classUnlockLevel"),
        price: player.rule("reclassCost"),
    };
    let bought = change.buy(player).await?;
    let (with_voucher, points_back) = bought.delivered;
    Ok(Chosen {
        class,
        price: bought.price,
        with_voucher,
        points_back,
    })
}
