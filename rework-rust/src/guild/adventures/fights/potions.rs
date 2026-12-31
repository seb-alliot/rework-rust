//! The potions drunk in the middle of a fight.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use entities_games::{
    rpg_inventory_item::Entity,
    rpg_item::{self as item, Model as Item},
};
use guild_progression::players::{
    Character,
    bag::{Bag, Taken},
};

pub trait Flasks: Character {
    /// The potions that heal, with how many they have, the weakest first: a strong one isn't
    /// wasted on a scratch.
    fn healing_potions(
        &self,
        db: &ADb,
    ) -> impl Future<Output = Result<Vec<(i32, Item)>, DbErr>> + Send {
        async move {
            let id = self.profile_id();
            let owned = search!(Entity => RpgProfileId eq id, Quantity gt 0)
                .into_select()
                .find_also_related(item::Entity)
                .filter(item::Column::Kind.eq("POTION"))
                .filter(item::Column::HpRestore.gt(0))
                .order_by_asc(item::Column::HpRestore)
                .all(db)
                .await?;
            let owned = owned.into_iter();
            Ok(owned
                .filter_map(|(line, potion)| Some((line.quantity, potion?)))
                .collect())
        }
    }

    /// Takes the weakest of them out of the bag; `None` when there are none left. It heals
    /// only once it is out: another screen may have drunk it.
    fn drink_weakest(&self, db: &ADb) -> impl Future<Output = Result<Option<Item>, DbErr>> + Send {
        async move {
            let potions = self.healing_potions(db).await?;
            if potions.is_empty() {
                return Ok(None);
            }
            let transaction = db.begin().await?;
            self.hold(&transaction).await?;
            for (_, potion) in &potions {
                let taken = self.take(&transaction, &potion.id, 1, Taken::Any).await?;
                if let Some(taken) = taken {
                    transaction.commit().await?;
                    return Ok(Some(taken.item));
                }
            }
            Ok(None)
        }
    }
}

impl<C: Character + ?Sized> Flasks for C {}
