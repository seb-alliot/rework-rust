//! What the score of a day is made from, read in the counters of the server.
//! Everything is read under its own identifier, tickets included, as the
//! bot does when it scores every server at night.
mod staff_and_channels;

use chrono::{Datelike, NaiveDate};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, DerivePartialModel};

use super::scoring::{Day, Habit, Measures, Week};
use crate::{
    median,
    reading::periods::{day_of_key, key, moved},
};
use entities_measures::{
    guild_daily_stat as daily, member_daily_stat as member_day, pulse_snapshot as snapshot,
};
use sea_query::Func;
use staff_and_channels::{Answers, Toxicity, answers, channels, health_alerts, tickets, toxicity};

/// The days the habits of the server come from.
const HABIT_DAYS: i64 = 28;

/// The previous scores a trend compares to.
const TREND_DAYS: i64 = 7;

/// What a score is made from, and the scores of the days before, the latest
/// first.
pub(super) struct Read {
    pub measures: Measures,
    pub previous_scores: Vec<i32>,
}

/// What the scores of neighbouring days are made from, read once for all of
/// them.
pub(super) struct Shared {
    days: Vec<(NaiveDate, Day)>,
    /// By day, as the counters write it.
    answers: HashMap<String, Answers>,
    toxicity: HashMap<String, Toxicity>,
}

/// What the days from `first` to `last` are measured with.
pub(super) async fn shared_by(
    db: &ADb,
    guild_id: &str,
    (first, last): (NaiveDate, NaiveDate),
) -> Result<Shared, DbErr> {
    let (days, answers, toxicity) = tokio::try_join!(
        days_around(db, guild_id, (first, last)),
        answers(db, guild_id, (first, last)),
        toxicity(db, guild_id, (first, last)),
    )?;
    Ok(Shared {
        days,
        answers,
        toxicity,
    })
}

/// `date` must be one of the days `shared` was read for.
pub(super) async fn of_day(
    db: &ADb,
    guild_id: &str,
    date: NaiveDate,
    shared: &Shared,
) -> Result<Read, DbErr> {
    let (tickets, alerts, previous_scores, active) = tokio::try_join!(
        tickets(db, guild_id, date),
        health_alerts(db, guild_id, date),
        scores_before(db, guild_id, date),
        active_members(db, guild_id, date),
    )?;
    let habits_from = moved(date, -HABIT_DAYS);
    let days: Vec<&(NaiveDate, Day)> = shared
        .days
        .iter()
        .filter(|(day, _)| (habits_from..=date).contains(day))
        .collect();
    let answers = shared.answers.get(&key(date)).copied().unwrap_or_default();
    let toxicity = shared.toxicity.get(&key(date)).copied().unwrap_or_default();
    let channels = channels(db, guild_id, date).await?;
    let unhealthy = if channels > 0 {
        alerts.min(channels)
    } else {
        alerts
    };

    let before: Vec<_> = days.iter().filter(|(day, _)| *day < date).collect();
    let weekday = date.weekday();
    let same_weekday = before.iter().filter(|(day, _)| day.weekday() == weekday);
    let last_week: Vec<&Day> = days
        .iter()
        .filter(|(day, _)| *day >= moved(date, -6))
        .map(|(_, day)| day)
        .collect();
    let measures = Measures {
        day: days
            .iter()
            .find(|(day, _)| *day == date)
            .map(|(_, day)| *day)
            .unwrap_or_default(),
        habit: habit_of(before.iter().map(|(_, day)| day)),
        weekday_habit: habit_of(same_weekday.map(|(_, day)| day)),
        week: (!last_week.is_empty()).then(|| Week {
            joined: last_week.iter().map(|day| day.joined).sum(),
            left: last_week.iter().map(|day| day.left).sum(),
            days: last_week.len(),
        }),
        tickets_open: tickets.0,
        tickets_resolved: tickets.1,
        channels_healthy: (channels - unhealthy).max(0),
        channels_unhealthy: unhealthy,
        active_on_day: active.0,
        active_over_month: active.1,
        answered: answers.0,
        answered_fast: answers.1,
        unanswered: answers.2,
        analyzed: toxicity.0,
        toxic: toxicity.1,
    };
    Ok(Read {
        measures,
        previous_scores,
    })
}

/// The middle day of `days`; `None` without a day that had anyone.
fn habit_of<'a>(days: impl Iterator<Item = &'a Day>) -> Option<Habit> {
    let days: Vec<&Day> = days.filter(|day| day.humans > 0.0).collect();
    let usual = |value: fn(&Day) -> i32| {
        let shares = days
            .iter()
            .map(|day| f64::from(value(day)) / day.humans)
            .collect();
        median(shares)
    };
    Some(Habit {
        messages_per_human: usual(|day| day.messages)?,
        voice_per_human: usual(|day| day.voice_minutes)?,
        participation: usual(|day| day.active)?,
        days: days.len(),
    })
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "daily::Entity")]
struct Counted {
    date_key: String,
    total_members: i32,
    total_bots: i32,
    total_humans: i32,
    messages_count: i32,
    voice_minutes: i32,
    active_members: i32,
    active_voice_members: i32,
    members_joined: i32,
    members_left: i32,
    sanctions_count: i32,
}

/// The days the habits of `first` to `last` are read from, `last` included.
async fn days_around(
    db: &ADb,
    guild_id: &str,
    (first, last): (NaiveDate, NaiveDate),
) -> Result<Vec<(NaiveDate, Day)>, DbErr> {
    use daily::{Column, Entity};
    let days: Vec<Counted> = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(key(moved(first, -HABIT_DAYS))))
        .filter(Column::DateKey.lte(key(last)))
        .order_by_asc(Column::DateKey)
        .into_partial_model()
        .all(db)
        .await?;
    Ok(days
        .into_iter()
        .filter_map(|day| {
            // The oldest lines didn't tell humans from bots.
            let others = day.total_members - day.total_bots;
            let humans = [day.total_humans, others, day.total_members]
                .into_iter()
                .find(|count| *count > 0)
                .unwrap_or(0);
            let date = day_of_key(&day.date_key)?;
            Some((
                date,
                Day {
                    humans: f64::from(humans),
                    total_members: day.total_members,
                    messages: day.messages_count,
                    voice_minutes: day.voice_minutes,
                    active: day.active_members,
                    active_in_voice: day.active_voice_members,
                    joined: day.members_joined,
                    left: day.members_left,
                    sanctions: day.sanctions_count,
                },
            ))
        })
        .collect())
}

/// The latest first.
async fn scores_before(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<Vec<i32>, DbErr> {
    use snapshot::{Column, Entity};
    Entity::find()
        .select_only()
        .column(Column::Score)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(key(moved(date, -TREND_DAYS))))
        .filter(Column::DateKey.lt(key(date)))
        .order_by_desc(Column::DateKey)
        .into_tuple()
        .all(db)
        .await
}

/// Who wrote or talked on `date`, and over the month it ends.
async fn active_members(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<(i64, i64), DbErr> {
    use member_day::{Column, Entity};
    let members = || Func::count_distinct(Expr::col(Column::UserId));
    let on_day = Condition::all().add(Column::DateKey.eq(key(date)));
    let counts = Entity::find()
        .select_only()
        .expr_as(members().filter(on_day), "on_day")
        .expr_as(members(), "over_month")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(key(moved(date, 1 - HABIT_DAYS))))
        .filter(Column::DateKey.lte(key(date)))
        .filter(
            Condition::any()
                .add(Column::MessagesCount.gt(0))
                .add(Column::VoiceMinutes.gt(0)),
        )
        .into_tuple()
        .one(db)
        .await?;
    Ok(counts.unwrap_or_default())
}
