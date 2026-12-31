//! The salary of the work (`work`, and `workReward.ts`).
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{Condition, TransactionTrait};
use sea_query::ExprTrait;

use super::Purse;
use crate::{characters, players::Playing, refusals::Stopped};
use base_database::db::now;
use entities_games::rpg_profile::{Column, Entity};
use guild_rpg::chance::SeededRng;

/// The minutes to wait, whatever the server set.
const WAIT_MIN: std::ops::RangeInclusive<i32> = 1..=1440;

pub enum Work {
    Done {
        salary: i32,
        xp: i32,
        balance: i32,
        /// The new level, when the experience reached one.
        level_up: Option<i32>,
    },
    /// When they may work again.
    Waiting(NaiveDateTime),
}

pub(super) async fn work(player: &impl Playing) -> Result<Work, Stopped> {
    let (db, settings) = (player.db(), player.settings());
    let character = player.player().await?;
    let at = now();
    let minutes = Ord::clamp(
        settings.work_cooldown_min,
        *WAIT_MIN.start(),
        *WAIT_MIN.end(),
    );
    let wait = TimeDelta::minutes(i64::from(minutes));
    if let Some(again) = character
        .last_work
        .map(|last| last + wait)
        .filter(|again| *again > at)
    {
        return Ok(Work::Waiting(again));
    }

    let mut luck = SeededRng::unguessable();
    let salary = luck
        .between(settings.work_reward_min, settings.work_reward_max)
        .saturating_add(character.level.saturating_mul(settings.work_level_bonus));
    let xp = settings.work_xp_reward;
    let transaction = db.begin().await?;
    let worked = Entity::update_many()
        .col_expr(Column::Balance, Expr::col(Column::Balance).add(salary))
        .col_expr(Column::Xp, Expr::col(Column::Xp).add(xp))
        .col_expr(Column::LastWork, Expr::value(at))
        .col_expr(Column::UpdatedAt, Expr::value(at))
        .filter(Column::Id.eq(character.id.as_str()))
        .filter(
            Condition::any()
                .add(Column::LastWork.is_null())
                .add(Column::LastWork.lte(at - wait)),
        )
        .exec_with_returning(&transaction)
        .await?;
    let Some(worked) = worked.into_iter().next() else {
        transaction.rollback().await?;
        let current = Entity::find_by_id(character.id).one(db).await?;
        let last = current.and_then(|current| current.last_work);
        return Ok(Work::Waiting(last.unwrap_or(at) + wait));
    };
    let level_up = characters::climb(&transaction, player.data_id(), player.user_id()).await?;
    transaction.commit().await?;
    player.count_coins(i64::from(salary)).await;
    Ok(Work::Done {
        salary,
        xp,
        balance: worked.balance,
        level_up,
    })
}
