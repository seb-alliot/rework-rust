//! The games played for a stake: the dice, the roulette, rock paper scissors
//! (`registerGambleAttempt`, `takeBet` and `creditBalance` of `economyService.ts`).
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use sea_query::ExprTrait;

use super::Purse;
use crate::{
    as_column,
    players::{Character, Playing},
    refusals::{Refusal, Stopped},
};
use base_database::db::now;
use entities_games::{
    economy_config::Model as Settings,
    rpg_profile::{Column, Entity, Model as Player},
};
use guild_rpg::chance::SeededRng;

/// The games of a day are counted from the first one.
const WINDOW: TimeDelta = TimeDelta::hours(24);

/// A game, among those of its day.
pub struct GameOfDay {
    /// Its rank, from 1.
    pub count: i32,
    /// When the first one was played.
    pub since: NaiveDateTime,
}

/// The games of chance of a player, a free one (`/guess`) counted as the others.
pub trait DailyGames {
    /// The game they are about to play, refused past the limit of the server. Read while
    /// the player is held.
    fn next_game(&self, settings: &Settings) -> Result<GameOfDay, Refusal>;
}

impl DailyGames for Player {
    fn next_game(&self, settings: &Settings) -> Result<GameOfDay, Refusal> {
        let at = now();
        let window = self.daily_bet_window_start;
        let window = window.filter(|start| *start > at - WINDOW);
        let games = window.map_or(0, |_| self.daily_bet_count);
        if games >= settings.max_daily_bets {
            let values = [("max", i64::from(settings.max_daily_bets))];
            return Err(Refusal::counting("eco_err_bet_daily_limit", &values));
        }
        Ok(GameOfDay {
            count: games + 1,
            since: window.unwrap_or(at),
        })
    }
}

/// A game once played and paid.
pub struct Played<O> {
    pub outcome: O,
    /// Below zero for a stake lost.
    pub net_gain: i64,
    pub balance: i32,
}

/// A game writes how it is drawn and what it pays; the limits, the stake and the payment
/// are the same for all.
pub trait StakedGame: Sync {
    type Outcome: Send + Sync;

    fn play(&self, luck: &mut SeededRng) -> Self::Outcome;

    /// What comes back, the stake included: 0 for a stake lost.
    fn payout(&self, outcome: &Self::Outcome, stake: i32) -> i64;

    /// What is said to who has only `balance`.
    fn too_poor(&self, balance: i32, stake: i32) -> Refusal;

    /// Why this player can't play this game now.
    fn refusal(&self, _player: &Player) -> Option<Refusal> {
        None
    }

    /// What else the game changes on the player, in the same transaction.
    fn settle(
        &self,
        _transaction: &DatabaseTransaction,
        _player: &Player,
        _outcome: &Self::Outcome,
    ) -> impl Future<Output = Result<(), DbErr>> + Send {
        async { Ok(()) }
    }

    /// Plays a stake. It is taken, drawn and paid in one transaction: a failure costs
    /// neither the stake nor a game of the day.
    fn bet(
        &self,
        player: &impl Playing,
        stake: i32,
    ) -> impl Future<Output = Result<Played<Self::Outcome>, Stopped>> + Send {
        async move {
            let settings = player.settings();
            if stake <= 0 {
                return Err(Refusal::of("eco_err_amount_positive", &[]).into());
            }
            let known = player.player().await?;
            let transaction = player.db().begin().await?;
            let held = known.hold(&transaction).await?;
            if held.balance < stake {
                return Err(self.too_poor(held.balance, stake).into());
            }
            if let Some(refusal) = self.refusal(&held) {
                return Err(refusal.into());
            }
            if stake > settings.max_bet_amount {
                let most = settings.max_bet_amount.to_string();
                let values = [
                    ("max", most.as_str()),
                    ("emoji", settings.currency_emoji.as_str()),
                ];
                return Err(Refusal::of("eco_err_bet_max", &values).into());
            }
            let game = held.next_game(settings)?;

            let outcome = self.play(&mut SeededRng::unguessable());
            let net_gain = self.payout(&outcome, stake) - i64::from(stake);
            let left = Expr::col(Column::Balance).add(as_column(net_gain));
            let written = Entity::update_many()
                .col_expr(Column::Balance, left)
                .col_expr(Column::DailyBetCount, Expr::value(game.count))
                .col_expr(Column::DailyBetWindowStart, Expr::value(game.since))
                .col_expr(Column::UpdatedAt, Expr::value(now()))
                .filter(Column::Id.eq(held.id.as_str()))
                .exec_with_returning(&transaction)
                .await?;
            self.settle(&transaction, &held, &outcome).await?;
            transaction.commit().await?;
            // The stake that comes back isn't a gain.
            player.count_coins(net_gain).await;
            let balance = written.first().map_or(held.balance, |row| row.balance);
            Ok(Played {
                outcome,
                net_gain,
                balance,
            })
        }
    }
}
