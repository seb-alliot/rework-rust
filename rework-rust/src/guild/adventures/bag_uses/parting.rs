//! One piece out of a bag for good, sold or taken apart: the one worn stays, and a forged
//! one only goes when it is named.
use runique::sea_orm::DatabaseTransaction;

use entities_games::{rpg_item::Model as Item, rpg_profile::Model as Player};
use guild_progression::{
    players::{
        bag::{Bag, Taken},
        copies::Copies,
        slots::Wears,
    },
    refusals::{Refusal, Stopped},
};

pub(super) trait Parting: Sync {
    /// The refusals: the only one left is worn, or those left are all forged.
    const WORN: &'static str;
    const ONLY_FORGED: &'static str;

    fn item_id(&self) -> &str;
    /// The forged copy, `None` for a plain one.
    fn copy_id(&self) -> Option<&str>;

    /// Takes the piece out of the bag of `player`, who is held.
    fn take_out(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> impl Future<Output = Result<Item, Stopped>> + Send {
        async move {
            if let Some(copy_id) = self.copy_id() {
                return match player.take_copy(transaction, copy_id).await? {
                    Some(taken) if taken.item.id == self.item_id() => Ok(taken.item),
                    _ => Err(Refusal::of("rpg_err_copy_gone", &[]).into()),
                };
            }
            let item_id = self.item_id();
            let taken = player.take(transaction, item_id, 1, Taken::Plain).await?;
            taken.map(|line| line.item).ok_or_else(|| {
                let is_worn = player.slot_of(item_id).is_some();
                let why = if is_worn {
                    Self::WORN
                } else {
                    Self::ONLY_FORGED
                };
                Refusal::of(why, &[]).into()
            })
        }
    }
}
