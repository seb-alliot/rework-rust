//! What the players own (`rpgInventoryWrites.ts`).
//!
//! Everything but [`Bag::put`] is done while the character is held
//! ([`Character::hold`](super::Character::hold)).
use runique::{
    prelude::*,
    sea_orm::{Condition, DatabaseTransaction},
};
use sea_query::{ExprTrait, Func, OnConflict};

use super::{Character, slots::Wears};
use entities_games::{
    rpg_inventory_item::{ActiveModel, Column, Entity},
    rpg_item::{self as item, Model as Item},
    rpg_item_instance as copy,
    rpg_profile::{Entity as Profiles, Model as Player},
};

/// How many of an item a bag holds.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub quantity: i32,
    /// Neither forged nor enchanted.
    pub plain: i32,
    /// Whether the one worn was forged or enchanted.
    pub is_worn_forged: bool,
}

/// Which copies may be taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// Neither the forged ones nor the one worn.
    Plain,
    /// Any of them: the plain ones first, the one worn last.
    Any,
}

/// A line of a bag, as it was before anything was taken.
pub struct Line {
    pub quantity: i32,
    pub item: Item,
}

pub trait Bag: Character {
    /// Adds plain copies of an item.
    fn put(
        &self,
        db: &impl ConnectionTrait,
        item_id: &str,
        quantity: i32,
    ) -> impl Future<Output = Result<(), DbErr>> + Send {
        async move {
            // An old line below zero starts again from zero: what is given would only
            // fill the hole.
            let held = Expr::col((Entity, Column::Quantity));
            let held = Func::greatest([held, Expr::val(0)]);
            Entity::insert(ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                rpg_profile_id: Set(self.profile_id().to_string()),
                item_id: Set(item_id.to_string()),
                quantity: Set(quantity),
            })
            .on_conflict(
                OnConflict::columns([Column::RpgProfileId, Column::ItemId])
                    .value(Column::Quantity, Expr::expr(held).add(quantity))
                    .to_owned(),
            )
            .exec_without_returning(db)
            .await?;
            Ok(())
        }
    }

    fn held(
        &self,
        db: &impl ConnectionTrait,
        item_id: &str,
    ) -> impl Future<Output = Result<Held, DbErr>> + Send {
        async move {
            let id = self.profile_id();
            let quantity = quantity_of(db, id, item_id).await?;
            let forged: Vec<bool> = search!(copy::Entity => RpgProfileId eq id, ItemId eq item_id)
                .into_select()
                .select_only()
                .column(copy::Column::Equipped)
                .into_tuple()
                .all(db)
                .await?;
            let copies = i32::try_from(forged.len()).unwrap_or(i32::MAX);
            Ok(Held {
                quantity,
                plain: Ord::max(0, quantity - copies),
                is_worn_forged: forged.contains(&true),
            })
        }
    }

    /// The copies that may be sold, given or melted: neither forged nor worn.
    fn free_plain(
        &self,
        transaction: &DatabaseTransaction,
        item_id: &str,
    ) -> impl Future<Output = Result<i32, DbErr>> + Send {
        async move {
            let id = self.profile_id();
            let player: Player = Profiles::find_by_id(id)
                .one(transaction)
                .await?
                .ok_or_else(|| DbErr::RecordNotFound(format!("rpg_profiles {id}")))?;
            let held = self.held(transaction, item_id).await?;
            let is_worn_plain = player.slot_of(item_id).is_some() && !held.is_worn_forged;
            Ok(Ord::max(0, held.plain - i32::from(is_worn_plain)))
        }
    }

    /// Takes copies out; `None`, and nothing taken, when there aren't enough.
    fn take(
        &self,
        transaction: &DatabaseTransaction,
        item_id: &str,
        quantity: i32,
        which: Taken,
    ) -> impl Future<Output = Result<Option<Line>, DbErr>> + Send {
        async move {
            let id = self.profile_id();
            let before = quantity_of(transaction, id, item_id).await?;
            if before < quantity
                || (which == Taken::Plain
                    && self.free_plain(transaction, item_id).await? < quantity)
            {
                return Ok(None);
            }
            let Some(item) = item::Entity::find_by_id(item_id).one(transaction).await? else {
                return Ok(None);
            };
            if !self.lessen(transaction, item_id, quantity).await? {
                return Ok(None);
            }
            if which == Taken::Any {
                self.trim_copies(transaction, item_id).await?;
            }
            Ok(Some(Line {
                quantity: before,
                item,
            }))
        }
    }

    /// Lowers the line of an item, removed once empty; `false` when it holds less.
    fn lessen(
        &self,
        transaction: &DatabaseTransaction,
        item_id: &str,
        quantity: i32,
    ) -> impl Future<Output = Result<bool, DbErr>> + Send {
        async move {
            let line = || {
                Condition::all()
                    .add(Column::RpgProfileId.eq(self.profile_id()))
                    .add(Column::ItemId.eq(item_id))
            };
            let left = Expr::col(Column::Quantity).sub(quantity);
            let lowered = Entity::update_many()
                .col_expr(Column::Quantity, left)
                .filter(line())
                .filter(Column::Quantity.gte(quantity))
                .exec(transaction)
                .await?;
            // Asked to the database: a loot may have been added without holding the
            // character.
            Entity::delete_many()
                .filter(line())
                .filter(Column::Quantity.lte(0))
                .exec(transaction)
                .await?;
            Ok(lowered.rows_affected > 0)
        }
    }

    /// Removes the forged copies the line no longer holds: the least forged first, the
    /// one worn last.
    fn trim_copies(
        &self,
        transaction: &DatabaseTransaction,
        item_id: &str,
    ) -> impl Future<Output = Result<(), DbErr>> + Send {
        async move {
            let id = self.profile_id();
            let left = quantity_of(transaction, id, item_id).await?;
            let copies: Vec<String> = search!(copy::Entity =>
                RpgProfileId eq id, ItemId eq item_id, asc Equipped, asc Upgrade,
                asc CreatedAt)
            .into_select()
            .select_only()
            .column(copy::Column::Id)
            .into_tuple()
            .all(transaction)
            .await?;
            let surplus = copies.len().saturating_sub(left as usize);
            if surplus > 0 {
                copy::Entity::delete_many()
                    .filter(copy::Column::Id.is_in(copies.into_iter().take(surplus)))
                    .exec(transaction)
                    .await?;
            }
            Ok(())
        }
    }
}

impl<C: Character + ?Sized> Bag for C {}

/// How many of the item the line says, never below zero.
async fn quantity_of(
    db: &impl ConnectionTrait,
    profile_id: &str,
    item_id: &str,
) -> Result<i32, DbErr> {
    let quantity: Option<i32> = search!(Entity => RpgProfileId eq profile_id, ItemId eq item_id)
        .into_select()
        .select_only()
        .column(Column::Quantity)
        .into_tuple()
        .one(db)
        .await?;
    Ok(Ord::max(0, quantity.unwrap_or(0)))
}
