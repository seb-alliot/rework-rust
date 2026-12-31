//! How a fight is written once it is over: the health, the wait, the gains and the journal,
//! all of them or none.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait, UpdateMany},
};
use sea_query::{ExprTrait, Func};

use super::tolls::Toll;
use base_database::db::now;
use entities_games::{
    rpg_battle::ActiveModel as Journal,
    rpg_item::Model as Item,
    rpg_monster::Model as Monster,
    rpg_profile::{Column, Entity, Model as Player},
};
use guild_economy::creatures::loot::{Loot, Lootable};
use guild_progression::{
    characters,
    players::{
        Character, Playing,
        bag::Bag,
        rewards::{Rewarded, Winnings},
    },
    purses::Purse,
};
use guild_rpg::chance::{SeededRng, js_numbers::rounded_i32};

/// The share of the experience a defeat still gives.
const LEARNT_FROM_DEFEAT: f64 = 0.15;
/// For an item the staff gave no emoji.
pub const USUAL_ITEM: &str = "📦";

/// What a fight does to the health of a player. By difference: a potion drunk from another
/// screen during the fight stays.
#[derive(Clone, Copy, Debug)]
pub enum Wound {
    /// They fell.
    Down,
    By {
        change: i32,
        most: i32,
    },
}

impl Wound {
    /// The new value of the health of the player, at least one.
    pub fn health(self) -> Expr {
        match self {
            Self::Down => Expr::val(1),
            Self::By { change, most } => {
                let held = || Expr::col(Column::Health);
                let most = Expr::expr(Func::greatest([held(), Expr::val(most)]));
                let left = Expr::expr(Func::least([most, held().add(change)]));
                Expr::expr(Func::greatest([Expr::val(1), left]))
            }
        }
    }
}

pub struct Dropped {
    pub item: Item,
    pub emoji: String,
}

/// What a player leaves a fight with.
pub struct Spoils {
    pub winnings: Winnings,
    pub drop: Option<Dropped>,
    /// The level they reached.
    pub level: Option<i32>,
}

pub trait Battle: Sync {
    /// The player as they were when the fight began.
    fn character(&self) -> &Player;
    fn creature(&self) -> &Monster;
    fn toll(&self) -> &Toll;
    fn dealt(&self) -> f64;
    fn taken(&self) -> f64;
    fn wound(&self) -> Wound;

    /// What a defeat leaves them.
    fn wound_of_defeat(&self) -> Wound {
        self.wound()
    }

    /// What the creature leaves, once raised by all that raises it.
    fn raised(
        &self,
        _: &impl Playing,
        loot: Loot,
    ) -> impl Future<Output = Result<Loot, DbErr>> + Send {
        async move { Ok(loot) }
    }

    /// Pays a victory.
    fn won(&self, player: &impl Playing) -> impl Future<Output = Result<Spoils, DbErr>> + Send {
        async move {
            let loot = self.creature().loot(&mut SeededRng::unguessable());
            let loot = self.raised(player, loot).await?;
            // Bot: rpgPanelService.ts, end of `startFightSession`, and combatService.ts: an
            // item missing from the catalogue was announced and counted, but never given.
            let drop = match loot.drop {
                Some(drop) => player.item_named(&drop.item_name).await?.map(|item| {
                    let emoji = Some(drop.emoji).filter(|emoji| !emoji.is_empty());
                    let emoji = emoji.unwrap_or_else(|| USUAL_ITEM.to_string());
                    Dropped { item, emoji }
                }),
                None => None,
            };
            let mut spoils = Spoils {
                winnings: player.winnings(loot.xp, loot.coins).await?,
                drop,
                level: None,
            };
            let transaction = player.db().begin().await?;
            let character = self.character().hold(&transaction).await?;
            if let Some(Dropped { item, .. }) = &spoils.drop {
                character.put(&transaction, &item.id, 1).await?;
            }
            let beaten = if self.creature().is_boss {
                Column::TotalBossesKilled
            } else {
                Column::TotalMonstersKilled
            };
            wounded(self, self.wound())
                .col_expr(beaten, Expr::col(beaten).add(1))
                .exec(&transaction)
                .await?;
            spoils.level = paid(self, player, &transaction, true, &spoils).await?;
            transaction.commit().await?;
            player.count_coins(spoils.winnings.coins).await;
            Ok(spoils)
        }
    }

    /// Writes a defeat, which still teaches something.
    // Bot: the experience of a defeat never climbed a level before the next victory.
    fn lost(&self, player: &impl Playing) -> impl Future<Output = Result<Spoils, DbErr>> + Send {
        async move {
            let xp = f64::from(self.creature().xp_reward) * LEARNT_FROM_DEFEAT;
            let mut spoils = Spoils {
                winnings: Winnings {
                    xp: xp.floor() as i64,
                    ..Winnings::default()
                },
                drop: None,
                level: None,
            };
            let transaction = player.db().begin().await?;
            self.character().hold(&transaction).await?;
            wounded(self, self.wound_of_defeat())
                .exec(&transaction)
                .await?;
            spoils.level = paid(self, player, &transaction, false, &spoils).await?;
            transaction.commit().await?;
            Ok(spoils)
        }
    }

    /// Writes a fight nobody won: they fled, or stopped answering.
    fn left(&self, db: &ADb) -> impl Future<Output = Result<(), DbErr>> + Send {
        async move {
            wounded(self, self.wound()).exec(db).await?;
            Ok(())
        }
    }
}

/// The health the fight leaves, and the wait that starts again.
fn wounded(battle: &(impl Battle + ?Sized), wound: Wound) -> UpdateMany<Entity> {
    let (last, at) = battle.toll().again();
    Entity::update_many()
        .col_expr(Column::Health, wound.health())
        .col_expr(last, Expr::value(at))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(battle.character().id.as_str()))
}

/// Writes the fight in the journal, then gives its coins and its experience: a level heals,
/// so it comes last. Gives the level reached.
async fn paid(
    battle: &(impl Battle + ?Sized),
    player: &impl Playing,
    transaction: &DatabaseTransaction,
    won: bool,
    spoils: &Spoils,
) -> Result<Option<i32>, DbErr> {
    let whole = |amount: i64| i32::try_from(amount).unwrap_or(i32::MAX);
    let (creature, winnings) = (battle.creature(), spoils.winnings);
    let (data_id, user_id) = (player.data_id(), player.user_id());
    let drop = spoils.drop.as_ref();
    let journal = Journal {
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        monster_id: Set(creature.id.clone()),
        monster_name: Set(creature.name.clone()),
        won: Set(won),
        damage_dealt: Set(rounded_i32(battle.dealt())),
        damage_taken: Set(rounded_i32(battle.taken())),
        xp_earned: Set(whole(winnings.xp)),
        coins_earned: Set(whole(winnings.coins)),
        item_dropped: Set(drop.map(|drop| drop.item.name.clone())),
        ..Default::default()
    };
    journal.insert(transaction).await?;
    characters::earn(transaction, data_id, user_id, winnings.coins, winnings.xp).await
}
