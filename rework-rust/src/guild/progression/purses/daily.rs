//! The coins of the day (`claimDaily`, and `rpgDailyBonusPolicy.ts`).
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::Condition;
use sea_query::ExprTrait;

use super::Purse;
use crate::{game_rules, players::Playing, refusals::Stopped};
use base_database::db::now;
use entities_games::{
    economy_config::Model as Settings,
    rpg_profile::{Column, Entity},
};
use guild_rpg::chance::{
    SeededRng,
    js_numbers::{floor_i32, rounded},
};

const HOUR_MS: i64 = 3_600_000;
const MINUTE_MS: i64 = 60_000;

pub enum Daily {
    Claimed {
        reward: i32,
        /// What it would have been without the days in a row.
        base: i32,
        streak: i32,
        balance: i32,
    },
    /// Already claimed: what is left to wait.
    Waiting { hours: i64, minutes: i64 },
}

/// Days in a row: a day is only lost a day after it could be claimed.
fn streak_after(
    last: Option<NaiveDateTime>,
    before: i32,
    at: NaiveDateTime,
    wait: TimeDelta,
) -> i32 {
    match last {
        Some(last) if at - last <= wait + TimeDelta::hours(24) => {
            Ord::max(0, before).saturating_add(1)
        }
        _ => 1,
    }
}

/// What `streak` days in a row add, as a share: the first ones more than the next.
fn bonus_of(settings: &Settings, streak: i32) -> f64 {
    if streak <= 1 {
        return 0.0;
    }
    let share = |name| f64::from(game_rules::in_place(settings, name)) / 100.0;
    let days = streak - 1;
    let early = Ord::min(days, game_rules::in_place(settings, "dailyStreakEarlyDays"));
    let bonus = f64::from(early) * share("dailyStreakEarlyStepPct")
        + f64::from(days - early) * share("dailyStreakLateStepPct");
    share("dailyStreakMaxBonusPct").min(rounded(bonus * 100.0) / 100.0)
}

fn waiting(left_ms: i64) -> Daily {
    let left = Ord::max(0, left_ms);
    Daily::Waiting {
        hours: left / HOUR_MS,
        minutes: left % HOUR_MS / MINUTE_MS,
    }
}

pub(super) async fn claim(player: &impl Playing) -> Result<Daily, Stopped> {
    let (db, settings) = (player.db(), player.settings());
    let character = player.player().await?;
    let at = now();
    let wait = TimeDelta::hours(i64::from(settings.daily_cooldown_hour));
    let left = |last: NaiveDateTime| (wait - (at - last)).num_milliseconds();
    if let Some(left) = character.last_daily.map(left).filter(|left| *left > 0) {
        return Ok(waiting(left));
    }

    let mut luck = SeededRng::unguessable();
    let base = luck.between(settings.daily_reward_min, settings.daily_reward_max);
    let streak = streak_after(character.last_daily, character.daily_streak, at, wait);
    let reward = floor_i32(f64::from(base) * (1.0 + bonus_of(settings, streak)));
    // Of two clicks at once, only one still finds the wait over.
    let claimed = Entity::update_many()
        .col_expr(Column::Balance, Expr::col(Column::Balance).add(reward))
        .col_expr(Column::LastDaily, Expr::value(at))
        .col_expr(Column::DailyStreak, Expr::value(streak))
        .col_expr(Column::UpdatedAt, Expr::value(at))
        .filter(Column::Id.eq(character.id.as_str()))
        .filter(
            Condition::any()
                .add(Column::LastDaily.is_null())
                .add(Column::LastDaily.lte(at - wait)),
        )
        .exec_with_returning(db)
        .await?;
    let Some(claimed) = claimed.into_iter().next() else {
        let current = Entity::find_by_id(character.id).one(db).await?;
        let last = current.and_then(|current| current.last_daily);
        return Ok(waiting(left(last.unwrap_or(at))));
    };
    player.count_coins(i64::from(reward)).await;
    Ok(Daily::Claimed {
        reward,
        base,
        streak,
        balance: claimed.balance,
    })
}
