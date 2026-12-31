//! The gear a player wears, as the forge and the altar work on it.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use entities_games::{
    rpg_item::{Column, Entity as Items, Model as Item},
    rpg_profile::Model as Player,
};
use guild_progression::{
    players::{
        copies::{Copies, Progression},
        slots::{Slot, Wears},
    },
    refusals::{Refusal, Stopped},
};

pub struct WornPiece {
    pub slot: Slot,
    pub item: Item,
    pub progression: Progression,
}

impl WornPiece {
    /// How far it is worked on now that the player is held; `None` once it is worn no more.
    pub(super) async fn as_it_is(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<Option<Progression>, DbErr> {
        let item_id = self.item.id.as_str();
        if player.worn_in(self.slot) != Some(item_id) {
            return Ok(None);
        }
        let copy = player.worn_copy(transaction, item_id).await?;
        Ok(Some(copy.as_ref().map(Progression::of).unwrap_or_default()))
    }
}

pub(super) trait WornPieces {
    /// All of it, in the order of the slots their level opens.
    fn pieces(&self, db: &ADb) -> impl Future<Output = Result<Vec<WornPiece>, DbErr>> + Send;

    fn piece_in(
        &self,
        db: &ADb,
        slot: Slot,
    ) -> impl Future<Output = Result<WornPiece, Stopped>> + Send;
}

impl WornPieces for Player {
    async fn pieces(&self, db: &ADb) -> Result<Vec<WornPiece>, DbErr> {
        let ids = self.worn_items();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let copies = self.copies(db, Some(&ids)).await?;
        let items = Items::find().filter(Column::Id.is_in(ids)).all(db).await?;
        let pieces = Slot::open_at(self.level).filter_map(|slot| {
            let item_id = self.worn_in(slot)?;
            let item = items.iter().find(|item| item.id == item_id)?;
            let mut copies = copies.iter();
            let copy = copies.find(|copy| copy.equipped && copy.item_id == item_id);
            Some(WornPiece {
                slot,
                item: item.clone(),
                progression: copy.map(Progression::of).unwrap_or_default(),
            })
        });
        Ok(pieces.collect())
    }

    async fn piece_in(&self, db: &ADb, slot: Slot) -> Result<WornPiece, Stopped> {
        let Some(item_id) = self.worn_in(slot) else {
            return Err(Refusal::of("rpg_err_slot_empty", &[]).into());
        };
        let Some(item) = Items::find_by_id(item_id).one(db).await? else {
            return Err(Refusal::of("rpg_err_equipped_missing", &[]).into());
        };
        let copy = self.worn_copy(db, item_id).await?;
        Ok(WornPiece {
            slot,
            item,
            progression: copy.as_ref().map(Progression::of).unwrap_or_default(),
        })
    }
}
