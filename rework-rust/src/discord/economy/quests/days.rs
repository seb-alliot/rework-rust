//! The days a member writes: in a row, and over the week. Counted at their first message
//! of the day, from the daily statistics.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{Doer, wanted::Wanted};
use base_redis::shared_with_bot::{keep, kept_as};
use entities_measures::member_daily_stat::{Column, Entity};
use guild_progression::quests::{Action, Objective};

const KEPT_SECONDS: u64 = 26 * 3600;
/// More than a week: the days of the week are all in the first ones read.
const AT_ONCE: u64 = 60;
const A_WEEK: i64 = 7;

/// Once a day for each quest: one created or opened since is counted at the next message.
pub async fn count(doer: &Doer<'_>, wanted: &Wanted, today: NaiveDate) -> Result<(), DbErr> {
    let Doer {
        engine,
        guild_id,
        user_id,
    } = *doer;
    if wanted.about_days.is_empty() {
        return Ok(());
    }
    let key = format!("quests:presence:{guild_id}:{user_id}:{today}");
    let counted: Vec<String> = kept_as(engine, &key).await.unwrap_or_default();
    if wanted.about_days.iter().all(|id| counted.contains(id)) {
        return Ok(());
    }

    let (in_a_row, in_the_week) = active_days(&engine.db, guild_id, user_id, today).await?;
    let standings = [
        (Objective::ActiveStreak, in_a_row),
        (Objective::ActiveDays, in_the_week),
    ];
    for (objective, days) in standings {
        if wanted.has(&objective) {
            doer.track(objective, days, Action::default()).await;
        }
    }
    // Only now: a failure above leaves the day to the next message.
    keep(engine, &key, &wanted.about_days, KEPT_SECONDS).await;
    Ok(())
}

/// The days in a row until `today`, then those of the last seven. Today counts, whether its
/// statistics are written yet or not.
async fn active_days(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    today: NaiveDate,
) -> Result<(i64, i64), DbErr> {
    // Written so, the days are in the order of their texts.
    let day_before = |days: i64| (today - TimeDelta::days(days)).to_string();
    let a_week_ago = day_before(A_WEEK);
    let (mut in_a_row, mut in_the_week) = (1, 1);
    let mut before = today.to_string();
    loop {
        let days: Vec<String> = search!(Entity =>
            GuildId eq guild_id, UserId eq user_id, DateKey lt before.as_str(), desc DateKey)
        .into_select()
        .select_only()
        .column(Column::DateKey)
        .limit(AT_ONCE)
        .into_tuple()
        .all(db)
        .await?;
        let mut is_unbroken = days.len() as u64 == AT_ONCE;
        for day in days {
            if day > a_week_ago {
                in_the_week += 1;
            }
            if day == day_before(in_a_row) {
                in_a_row += 1;
            } else {
                is_unbroken = false;
            }
            before = day;
        }
        if !is_unbroken {
            return Ok((in_a_row, in_the_week));
        }
    }
}
