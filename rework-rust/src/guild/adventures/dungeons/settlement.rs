//! What going out of a dungeon pays: the loot of the bosses, and the chest once the last
//! floor fell. A defeat pays nothing.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use super::loot::{Loot, Stack};
use crate::fights::first_victory::Prize;
use entities_games::{
    rpg_dungeon::Model as Dungeon,
    rpg_dungeon_run::Model as Row,
    rpg_item::{Column as Item, Entity as Items},
    rpg_profile::{Column as Player, Entity as Players, Model as Character},
};
use guild_economy::rewards::reward_checks::items_of;
use guild_progression::{
    characters,
    players::{Playing, bag::Bag},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The last floor fell.
    Completed,
    /// Went out by themselves.
    Left,
    Defeated,
}

impl Outcome {
    pub(super) const fn written(self) -> &'static str {
        match self {
            Self::Completed => "COMPLETED",
            Self::Left => "LEFT",
            Self::Defeated => "DEFEATED",
        }
    }
}

/// Items of the loot, and whether they were put in the bag: one taken out of the catalogue
/// since it fell can't be.
pub struct Handed {
    pub stack: Stack,
    pub is_given: bool,
}

#[derive(Default)]
pub struct Paid {
    pub coins: i64,
    pub xp: i64,
    pub items: Vec<Handed>,
}

/// How a game ended.
pub struct Settlement {
    pub outcome: Outcome,
    pub dungeon: Dungeon,
    pub floors_cleared: i32,
    pub total_floors: usize,
    pub paid: Paid,
    /// The title and the role of the chest, when they were given.
    pub chest: Prize,
    /// The prize of who finishes the dungeon first, `None` for the others.
    pub first: Option<Prize>,
    /// The level they reached.
    pub level: Option<i32>,
}

impl Settlement {
    /// Without what only a finished dungeon gives.
    pub(super) fn of(
        outcome: Outcome,
        dungeon: Dungeon,
        (floors_cleared, total_floors): (i32, usize),
        paid: Paid,
    ) -> Self {
        Self {
            outcome,
            dungeon,
            floors_cleared,
            total_floors,
            paid,
            chest: Prize::default(),
            first: None,
            level: None,
        }
    }
}

pub(super) trait Settling: Playing {
    /// Pays the loot of a game, with the chest of `completed` when its last floor fell. In the
    /// transaction that ends the game, the character held.
    fn pay(
        &self,
        transaction: &DatabaseTransaction,
        character: &Character,
        run: &Row,
        completed: Option<&Dungeon>,
    ) -> impl Future<Output = Result<Paid, DbErr>> + Send {
        async move {
            let (mut coins, mut xp) = (i64::from(run.coins_earned), i64::from(run.xp_earned));
            let mut loot = Loot::all_in(&run.loot);
            if let Some(chest) = completed {
                coins += i64::from(chest.completion_coins);
                xp += i64::from(chest.completion_xp);
                let item_name = chest.completion_item_name.clone();
                loot.extend(
                    item_name
                        .filter(|name| !name.is_empty())
                        .map(|item_name| Loot {
                            item_name,
                            emoji: None,
                        }),
                );
            }
            if coins > 0 || xp > 0 {
                let (data_id, user_id) = (self.data_id(), self.user_id());
                characters::earn(transaction, data_id, user_id, coins, xp).await?;
            }

            let stacks = Stack::all_of(loot);
            let known = items_named(transaction, self.data_id(), &stacks).await?;
            let mut items = Vec::with_capacity(stacks.len());
            for mut stack in stacks {
                let item = known.get(&stack.loot.item_name);
                if let Some((item_id, emoji)) = item {
                    character.put(transaction, item_id, stack.quantity).await?;
                    stack.loot.emoji = stack.loot.emoji.or_else(|| Some(emoji.clone()));
                }
                items.push(Handed {
                    is_given: item.is_some(),
                    stack,
                });
            }
            Ok(Paid { coins, xp, items })
        }
    }

    /// The level a character reached with `xp`, when it is above the one they had. All is paid
    /// already: a failure is only logged.
    fn reached_level(
        &self,
        before: &Character,
        xp: i64,
    ) -> impl Future<Output = Option<i32>> + Send {
        async move {
            if xp <= 0 {
                return None;
            }
            let level: Result<Option<i32>, DbErr> = Players::find_by_id(before.id.as_str())
                .select_only()
                .column(Player::Level)
                .into_tuple()
                .one(self.db())
                .await;
            let level = level.unwrap_or_else(|error| {
                let (guild_id, user_id) = (self.guild_id(), self.user_id());
                tracing::warn!(%error, guild_id, user_id, "niveau après le donjon illisible");
                None
            });
            level.filter(|level| *level > before.level)
        }
    }
}

impl<P: Playing> Settling for P {}

/// The identifier and the emoji of each item, by its name.
async fn items_named(
    transaction: &DatabaseTransaction,
    data_id: &str,
    stacks: &[Stack],
) -> Result<HashMap<String, (String, String)>, DbErr> {
    if stacks.is_empty() {
        return Ok(HashMap::new());
    }
    let names = stacks.iter().map(|stack| stack.loot.item_name.as_str());
    // The item of the server comes last, and takes the place of the shipped one.
    let items: Vec<(String, String, String)> = Items::find()
        .select_only()
        .columns([Item::Name, Item::Id, Item::Emoji])
        .filter(Item::Name.is_in(names))
        .filter(items_of(data_id))
        .order_by_asc(Item::GuildId.is_not_null())
        .into_tuple()
        .all(transaction)
        .await?;
    let items = items.into_iter();
    Ok(items.map(|(name, id, emoji)| (name, (id, emoji))).collect())
}
