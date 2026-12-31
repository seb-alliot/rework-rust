//! The forged and enchanted copies of the items (`rpgItemInstanceService.ts`). An item
//! that is neither has no row of its own: it is only counted in the line of the bag.
use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::{ActiveValue::Unchanged, DatabaseTransaction};

use super::{Character, bag::Bag, slots::Wears};
use crate::refusals::{Refusal, Stopped};
use entities_games::{
    rpg_item::{self as item, Model as Item},
    rpg_item_instance::{ActiveModel, Column, Entity, Model as ForgedCopy},
    rpg_profile::Entity as Profiles,
};
use guild_rpg::characters::enchantments::cleaned;

/// How far a copy was worked on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progression {
    pub upgrade: i32,
    /// `{ id, tier }`, only those the game knows.
    pub enchantments: Vec<Value>,
}

impl Progression {
    pub fn of(copy: &ForgedCopy) -> Self {
        Self {
            upgrade: copy.upgrade,
            enchantments: cleaned(&copy.enchants),
        }
    }

    /// Whether nothing tells it from any other.
    pub fn is_blank(&self) -> bool {
        self.upgrade <= 0 && self.enchantments.is_empty()
    }
}

/// A copy out of a bag, on its way to somebody else.
pub struct TakenCopy {
    pub item: Item,
    pub progression: Progression,
}

pub trait Copies: Character {
    /// The copy of the item that is worn, `None` when it is a plain one.
    fn worn_copy(
        &self,
        db: &impl ConnectionTrait,
        item_id: &str,
    ) -> impl Future<Output = Result<Option<ForgedCopy>, DbErr>> + Send {
        async move {
            search!(Entity =>
                RpgProfileId eq self.profile_id(), ItemId eq item_id, Equipped eq true)
            .into_select()
            .one(db)
            .await
        }
    }

    /// The copies among those of `item_ids`, all of them without any, the most forged
    /// first.
    fn copies(
        &self,
        db: &impl ConnectionTrait,
        item_ids: Option<&[&str]>,
    ) -> impl Future<Output = Result<Vec<ForgedCopy>, DbErr>> + Send {
        async move {
            let mut copies = search!(Entity =>
                RpgProfileId eq self.profile_id(), desc Upgrade, asc CreatedAt)
            .into_select();
            if let Some(item_ids) = item_ids {
                copies = copies.filter(Column::ItemId.is_in(item_ids.iter().copied()));
            }
            copies.all(db).await
        }
    }

    fn copy_named(
        &self,
        db: &impl ConnectionTrait,
        copy_id: &str,
    ) -> impl Future<Output = Result<Option<ForgedCopy>, DbErr>> + Send {
        async move {
            search!(Entity => Id eq copy_id, RpgProfileId eq self.profile_id())
                .into_select()
                .one(db)
                .await
        }
    }

    /// Works on the copy worn; `false` when `change` gives nothing, the copy being no
    /// longer what it expected. A plain copy gets its own row, a blank one loses it.
    fn rework_worn(
        &self,
        transaction: &DatabaseTransaction,
        item_id: &str,
        change: impl FnOnce(Progression) -> Option<Progression> + Send,
    ) -> impl Future<Output = Result<bool, DbErr>> + Send {
        async move {
            let worn = self.worn_copy(transaction, item_id).await?;
            let current = worn.as_ref().map(Progression::of).unwrap_or_default();
            let Some(next) = change(current) else {
                return Ok(false);
            };
            match worn {
                Some(worn) if next.is_blank() => {
                    Entity::delete_by_id(worn.id).exec(transaction).await?;
                }
                Some(worn) => {
                    let row = ActiveModel {
                        id: Unchanged(worn.id),
                        upgrade: Set(next.upgrade),
                        enchants: Set(Value::Array(next.enchantments)),
                        ..Default::default()
                    };
                    row.update(transaction).await?;
                }
                None if next.is_blank() => {}
                None => {
                    written(self.profile_id(), item_id, next, true)
                        .insert(transaction)
                        .await?;
                }
            }
            Ok(true)
        }
    }

    /// Takes one forged copy out of the bag, `None` when it is no longer there.
    fn take_copy(
        &self,
        transaction: &DatabaseTransaction,
        copy_id: &str,
    ) -> impl Future<Output = Result<Option<TakenCopy>, Stopped>> + Send {
        async move {
            let Some(copy) = self.copy_named(transaction, copy_id).await? else {
                return Ok(None);
            };
            let item_id = copy.item_id.as_str();
            let Some(item) = item::Entity::find_by_id(item_id).one(transaction).await? else {
                return Ok(None);
            };
            if copy.equipped {
                // The mark isn't enough: a slot emptied by the staff may leave it behind.
                let player = Profiles::find_by_id(self.profile_id())
                    .one(transaction)
                    .await?;
                if player.is_some_and(|player| player.slot_of(item_id).is_some()) {
                    let values = [("item", item.name.as_str())];
                    return Err(Refusal::of("rpg_err_copy_equipped", &values).into());
                }
            }
            if !self.lessen(transaction, item_id, 1).await? {
                return Ok(None);
            }
            Entity::delete_by_id(copy.id.as_str())
                .exec(transaction)
                .await?;
            Ok(Some(TakenCopy {
                progression: Progression::of(&copy),
                item,
            }))
        }
    }

    /// Puts one copy in the bag as it was worked on.
    fn add_copy(
        &self,
        transaction: &DatabaseTransaction,
        item_id: &str,
        progression: Progression,
    ) -> impl Future<Output = Result<(), DbErr>> + Send {
        async move {
            self.put(transaction, item_id, 1).await?;
            if !progression.is_blank() {
                written(self.profile_id(), item_id, progression, false)
                    .insert(transaction)
                    .await?;
            }
            Ok(())
        }
    }
}

impl<C: Character + ?Sized> Copies for C {}

fn written(
    profile_id: &str,
    item_id: &str,
    progression: Progression,
    is_worn: bool,
) -> ActiveModel {
    ActiveModel {
        rpg_profile_id: Set(profile_id.to_string()),
        item_id: Set(item_id.to_string()),
        upgrade: Set(progression.upgrade),
        enchants: Set(Value::Array(progression.enchantments)),
        equipped: Set(is_worn),
        ..Default::default()
    }
}
