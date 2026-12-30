//! The figure a rule watches, and what it usually is. These tables belong to each server,
//! even in a network (`LOCAL_MODELS` of `networkScope.ts`).
mod days;

use std::ops::RangeInclusive;

use runique::{chrono::TimeDelta, prelude::*};

use super::rules::{Metric, Watched, Window, days_before, last_hour};
use crate::live;
use days::{Days, active_over, by_the_day};
use entities_measures::{
    analytics_alert_rule::Model, channel_response_daily_stat as responses,
    guild_hourly_stat as hourly, pulse_snapshot as pulse,
};

pub struct Reading {
    pub value: f64,
    pub baseline: Option<f64>,
}

pub enum Read {
    /// To look at again next time.
    NotYet,
    /// The period has nothing to weigh.
    Nothing,
    Found(Reading),
}

/// `at` is the instant the periods are counted back from.
pub async fn read(
    db: &ADb,
    rule: &Model,
    watched: Watched,
    at: NaiveDateTime,
) -> Result<Read, DbErr> {
    let guild_id = rule.guild_id.as_str();
    let is_weekly = watched.window == Window::Week;
    match watched.metric {
        Metric::ChannelRate => Ok(channel_rate(rule)),
        Metric::PulseScore => pulse_score(db, guild_id, is_weekly, at).await,
        Metric::UnansweredRate => unanswered(db, guild_id, is_weekly, at).await,
        metric if watched.window == Window::Hour => {
            let reading = by_the_hour(db, guild_id, metric, at).await?;
            Ok(Read::Found(reading))
        }
        Metric::ActiveMembers if is_weekly => {
            let (value, usual) = tokio::try_join!(
                active_over(db, guild_id, at, (7, 1)),
                active_over(db, guild_id, at, (14, 8)),
            )?;
            Ok(Read::Found(Reading {
                value,
                baseline: Some(usual),
            }))
        }
        metric => {
            let days = by_the_day(db, rule, metric, at).await?;
            let sum = |days_ago: RangeInclusive<i64>| -> f64 {
                let counted = days_ago.map(|days_ago| days.of(days_ago).unwrap_or(0.0));
                counted.sum()
            };
            let (value, usual) = if is_weekly {
                (sum(1..=7), sum(8..=14))
            } else {
                (sum(1..=1), sum(2..=8) / 7.0)
            };
            Ok(Read::Found(Reading {
                value,
                baseline: Some(usual),
            }))
        }
    }
}

/// By the hour: twice what the last half hour holds.
fn channel_rate(rule: &Model) -> Read {
    let channel = rule.channel_id.as_deref().and_then(|id| id.parse().ok());
    let (Some(channel), Ok(guild)) = (channel, rule.guild_id.parse()) else {
        return Read::Nothing;
    };
    live::messages_in(guild, channel).map_or(Read::NotYet, |messages| {
        Read::Found(Reading {
            value: f64::from(messages) * 2.0,
            baseline: None,
        })
    })
}

/// The last hour over, and the same hour of the seven days before.
async fn by_the_hour(
    db: &ADb,
    guild_id: &str,
    metric: Metric,
    at: NaiveDateTime,
) -> Result<Reading, DbErr> {
    use hourly::Entity;

    let (day, hour) = last_hour(at);
    let hour = i32::try_from(hour).unwrap_or(0);
    let today = day.to_string();
    let days: Vec<String> = (0..=7)
        .map(|days| (day - TimeDelta::days(days)).to_string())
        .collect();
    let lines = search!(Entity => GuildId eq guild_id, Hour eq hour, DateKey in (days))
        .all(db)
        .await?;
    let (mut value, mut before) = (0.0, 0.0);
    for line in lines {
        let counted = f64::from(match metric {
            Metric::Messages => line.messages_count,
            Metric::VoiceMinutes => line.voice_minutes,
            Metric::Joins => line.joins_count,
            Metric::Leaves => line.leaves_count,
            Metric::NetJoins => line.joins_count - line.leaves_count,
            _ => line.active_members,
        });
        if line.date_key == today {
            value = counted;
        } else {
            before += counted;
        }
    }
    Ok(Reading {
        value,
        baseline: Some(before / 7.0),
    })
}

/// The share of the questions left alone, against the week before.
async fn unanswered(
    db: &ADb,
    guild_id: &str,
    is_weekly: bool,
    at: NaiveDateTime,
) -> Result<Read, DbErr> {
    let (now, before) = if is_weekly {
        ((7, 1), (14, 8))
    } else {
        ((1, 1), (8, 2))
    };
    let (value, baseline) = tokio::try_join!(
        unanswered_over(db, guild_id, at, now),
        unanswered_over(db, guild_id, at, before),
    )?;
    Ok(value.map_or(Read::Nothing, |value| {
        Read::Found(Reading { value, baseline })
    }))
}

/// In percent, to a tenth; `None` without a question.
async fn unanswered_over(
    db: &ADb,
    guild_id: &str,
    at: NaiveDateTime,
    (first, last): (i64, i64),
) -> Result<Option<f64>, DbErr> {
    use responses::{Column, Entity};

    let first = days_before(at, first).to_string();
    let last = days_before(at, last).to_string();
    let sums: Option<(Option<i64>, Option<i64>)> = Entity::find()
        .select_only()
        .column_as(Column::Answered.sum(), "answered_sum")
        .column_as(Column::Unanswered.sum(), "unanswered_sum")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.between(first, last))
        .into_tuple()
        .one(db)
        .await?;
    let (answered, unanswered) = sums.unwrap_or_default();
    let (answered, unanswered) = (answered.unwrap_or(0), unanswered.unwrap_or(0));
    let asked = answered + unanswered;
    Ok((asked > 0).then(|| (unanswered as f64 / asked as f64 * 1000.0).round() / 10.0))
}

/// The score of the last day over, written during the night.
async fn pulse_score(
    db: &ADb,
    guild_id: &str,
    is_weekly: bool,
    at: NaiveDateTime,
) -> Result<Read, DbErr> {
    use pulse::{Column, Entity};

    let first = days_before(at, 14).to_string();
    let last = days_before(at, 1).to_string();
    let scores: Vec<(String, i32)> =
        search!(Entity => GuildId eq guild_id, DateKey range (first, last))
            .into_select()
            .select_only()
            .columns([Column::DateKey, Column::Score])
            .into_tuple()
            .all(db)
            .await?;
    let scores = scores.into_iter();
    let days = Days {
        at,
        counted: scores.map(|(day, score)| (day, score.into())).collect(),
    };
    let Some(yesterday) = days.of(1) else {
        return Ok(Read::NotYet);
    };
    let reading = if is_weekly {
        let week = days.mean(1..=7).unwrap_or(yesterday);
        Reading {
            value: (week * 10.0).round() / 10.0,
            baseline: days.mean(8..=14),
        }
    } else {
        Reading {
            value: yesterday,
            baseline: days.mean(2..=8),
        }
    };
    Ok(Read::Found(reading))
}
