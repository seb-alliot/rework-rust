//! What the score of a day is made from, read in the counters of the server.
//! Everything is read under its own identifier, tickets included, as the
//! bot does when it scores every server at night.
use chrono::{Datelike, NaiveDate};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Asterisk, Func};

use super::scoring::{Day, Habit, Measures, Week};
use crate::{
    discord::server::kind,
    entities::{
        aegis_member_daily_stat as tone, channel_daily_stat as channel_day,
        channel_health_alert::{self as health, ChannelHealthAlertStatus, ChannelHealthAlertType},
        channel_response_daily_stat as responses, guild_daily_stat as daily,
        member_daily_stat as member_day, pulse_snapshot as snapshot,
        ticket::{self, TicketStatus},
    },
    guild::analytics::{
        discord_server, median,
        periods::{day_of_key, key, moved, start_of_day},
    },
};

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

pub(super) async fn of_day(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<Read, DbErr> {
    let (days, tickets, alerts, previous_scores, active, answers, toxicity) = tokio::try_join!(
        days_until(db, guild_id, date),
        tickets(db, guild_id, date),
        health_alerts(db, guild_id, date),
        scores_before(db, guild_id, date),
        active_members(db, guild_id, date),
        answers(db, guild_id, date),
        toxicity(db, guild_id, date),
    )?;
    let channels = channels(db, guild_id, date).await?;
    let unhealthy = if channels > 0 {
        alerts.min(channels)
    } else {
        alerts
    };

    let before: Vec<&(NaiveDate, Day)> = days.iter().filter(|(day, _)| *day < date).collect();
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

/// The days up to `date` the habits are read from, `date` included.
async fn days_until(
    db: &ADb,
    guild_id: &str,
    date: NaiveDate,
) -> Result<Vec<(NaiveDate, Day)>, DbErr> {
    use daily::{Column, Entity};
    let days = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(key(moved(date, -HABIT_DAYS))))
        .filter(Column::DateKey.lte(key(date)))
        .order_by_asc(Column::DateKey)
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

/// The tickets still open when `date` ended, and those closed on it. A
/// request refused never became a ticket, and never closes.
async fn tickets(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<(i64, i64), DbErr> {
    use ticket::{Column, Entity};
    let (start, end) = (start_of_day(date), start_of_day(moved(date, 1)));
    let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
    let still_open = Condition::all()
        .add(Column::Status.ne(TicketStatus::Rejected))
        .add(Column::CreatedAt.lt(end))
        .add(
            Condition::any()
                .add(Column::ClosedAt.is_null())
                .add(Column::ClosedAt.gte(end)),
        );
    let closed = Condition::all()
        .add(Column::ClosedAt.gte(start))
        .add(Column::ClosedAt.lt(end));
    let counts = Entity::find()
        .select_only()
        .expr_as(count(still_open), "still_open")
        .expr_as(count(closed), "closed")
        .filter(Column::GuildId.eq(guild_id))
        .into_tuple()
        .one(db)
        .await?;
    Ok(counts.unwrap_or_default())
}

/// The channels told to split, archive or merge, and left as they are.
async fn health_alerts(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<i64, DbErr> {
    use health::{Column, Entity};
    let count = Entity::find()
        .select_only()
        .expr_as(Func::count(Expr::col(Asterisk)), "alerts")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Status.eq(ChannelHealthAlertStatus::Pending))
        .filter(Column::Kind.is_in([
            ChannelHealthAlertType::SplitSuggested,
            ChannelHealthAlertType::ArchiveSuggested,
            ChannelHealthAlertType::MergeSuggested,
        ]))
        .filter(Column::CreatedAt.lt(start_of_day(moved(date, 1))))
        .into_tuple()
        .one(db)
        .await?;
    Ok(count.unwrap_or(0))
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

/// The questions of `date` answered, those within a quarter of an hour, and
/// those left alone.
async fn answers(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<(i64, i64, i64), DbErr> {
    use responses::{Column, Entity};
    type Sums = (
        Option<i64>,
        Option<i64>,
        Option<i64>,
        Option<i64>,
        Option<i64>,
    );
    let sums: Option<Sums> = Entity::find()
        .select_only()
        .column_as(Column::Answered.sum(), "answered_sum")
        .column_as(Column::Unanswered.sum(), "unanswered_sum")
        .column_as(Column::Under1m.sum(), "under_1m_sum")
        .column_as(Column::Under5m.sum(), "under_5m_sum")
        .column_as(Column::Under15m.sum(), "under_15m_sum")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.eq(key(date)))
        .into_tuple()
        .one(db)
        .await?;
    let (answered, unanswered, one, five, fifteen) = sums.unwrap_or_default();
    let fast = [one, five, fifteen].into_iter().flatten().sum();
    Ok((answered.unwrap_or(0), fast, unanswered.unwrap_or(0)))
}

/// The messages of `date` Aegis read, and those it found toxic.
async fn toxicity(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<(i64, i64), DbErr> {
    use tone::{Column, Entity};
    let sums: Option<(Option<i64>, Option<i64>)> = Entity::find()
        .select_only()
        .column_as(Column::Analyzed.sum(), "analyzed_sum")
        .column_as(Column::Toxic.sum(), "toxic_sum")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.eq(key(date)))
        .into_tuple()
        .one(db)
        .await?;
    let (analyzed, toxic) = sums.unwrap_or_default();
    Ok((analyzed.unwrap_or(0), toxic.unwrap_or(0)))
}

/// The channels where people write, voice ones included; without Discord,
/// those the counters saw.
async fn channels(db: &ADb, guild_id: &str, date: NaiveDate) -> Result<i64, DbErr> {
    use channel_day::{Column, Entity};
    let (server, _) = discord_server(guild_id).await;
    let written_in = server.as_ref().as_ref().map_or(0, |server| {
        let kinds = [kind::TEXT, kind::ANNOUNCEMENT, kind::VOICE, kind::STAGE];
        let channels = server.channels.iter();
        channels
            .filter(|channel| kinds.contains(&channel.kind))
            .count()
    });
    if written_in > 0 {
        return Ok(i64::try_from(written_in).unwrap_or(i64::MAX));
    }
    let seen = Entity::find()
        .select_only()
        .expr_as(
            Func::count_distinct(Expr::col(Column::ChannelId)),
            "channels",
        )
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(key(moved(date, -HABIT_DAYS))))
        .filter(Column::DateKey.lte(key(date)))
        .into_tuple()
        .one(db)
        .await?;
    Ok(seen.unwrap_or(0))
}
