//! What happens in the channel day by day, and what it weighs in the server.
use runique::prelude::*;

use super::Reading;
use crate::reading::periods::{each_day, key, moved, today};
use base_writing::format::rounded;
use entities_measures::channel_daily_stat::{Column, Entity, Model};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownActivity {
    pub daily: Vec<DayOfChannel>,
    /// As many days, just before.
    pub previous_daily: Vec<DayOfChannel>,
    pub totals: Totals,
    pub previous: Sums,
    pub change: Changes,
    pub share: ShareOfServer,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayOfChannel {
    pub date_key: String,
    pub messages: i32,
    pub unique_authors: i32,
    pub voice_minutes: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub messages: i64,
    pub voice_minutes: i64,
    pub active_days: usize,
    pub unique_authors_avg: f64,
    pub avg_messages_per_day: f64,
    pub peak_date_key: Option<String>,
    pub peak_messages: i32,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sums {
    pub messages: i64,
    pub voice_minutes: i64,
}

/// In percent, `null` when nothing happened before nor now.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    pub messages: Option<i64>,
    pub voice_minutes: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareOfServer {
    pub messages_pct: f64,
    pub voice_pct: f64,
    /// Among the channels, by messages.
    pub rank: Option<usize>,
    pub channel_count: usize,
}

/// `part` of `whole` in percent, with one decimal; 0 of nothing.
pub(super) fn percent(part: i64, whole: i64) -> f64 {
    crate::share(part, whole).unwrap_or(0.0)
}

fn change(now: i64, before: i64) -> Option<i64> {
    if before > 0 {
        let change = (now - before) as f64 / before as f64;
        return Some(rounded(change * 100.0) as i64);
    }
    (now > 0).then_some(100)
}

fn sums(days: &[DayOfChannel]) -> Sums {
    let sum = |read: fn(&DayOfChannel) -> i32| days.iter().map(|day| i64::from(read(day))).sum();
    Sums {
        messages: sum(|day| day.messages),
        voice_minutes: sum(|day| day.voice_minutes),
    }
}

pub(super) async fn read(of: Reading<'_>) -> Result<ShownActivity, DbErr> {
    let today = today();
    let start = moved(today, 1 - of.days);
    let previous_start = moved(start, -of.days);
    let (days, channels) = tokio::try_join!(
        search!(Entity => GuildId eq of.guild_id, ChannelId eq of.channel_id,
            DateKey gte key(previous_start))
        .all(of.db),
        search!(Entity => GuildId eq of.guild_id, DateKey gte key(start))
            .into_select()
            .select_only()
            .column(Column::ChannelId)
            .expr(Column::MessagesCount.sum())
            .expr(Column::VoiceMinutes.sum())
            .group_by(Column::ChannelId)
            .into_tuple::<(String, Option<i64>, Option<i64>)>()
            .all(of.db),
    )?;
    let by_day: HashMap<&str, &Model> = days
        .iter()
        .map(|day| (day.date_key.as_str(), day))
        .collect();
    let read = |from, to| -> Vec<DayOfChannel> {
        each_day(from, to)
            .into_iter()
            .map(|day| {
                let date_key = key(day);
                let day = by_day.get(date_key.as_str());
                DayOfChannel {
                    messages: day.map_or(0, |day| day.messages_count),
                    unique_authors: day.map_or(0, |day| day.unique_authors),
                    voice_minutes: day.map_or(0, |day| day.voice_minutes),
                    date_key,
                }
            })
            .collect()
    };
    let daily = read(start, today);
    let previous_daily = read(previous_start, moved(start, -1));
    let (now, previous) = (sums(&daily), sums(&previous_daily));

    let authors: Vec<i64> = daily
        .iter()
        .map(|day| i64::from(day.unique_authors))
        .filter(|authors| *authors > 0)
        .collect();
    let unique_authors_avg = if authors.is_empty() {
        0.0
    } else {
        one_decimal(authors.iter().sum::<i64>() as f64 / authors.len() as f64)
    };
    let mut peak: Option<&DayOfChannel> = None;
    for day in &daily {
        if day.messages > peak.map_or(0, |peak| peak.messages) {
            peak = Some(day);
        }
    }

    let messages_of = |messages: Option<i64>| messages.unwrap_or(0);
    let own = channels.iter().find(|(id, ..)| id == of.channel_id);
    let own_messages = own.map(|(_, messages, _)| messages_of(*messages));
    let rank = own_messages.map(|own| {
        let ahead = channels
            .iter()
            .filter(|(_, messages, _)| messages_of(*messages) > own)
            .count();
        ahead + 1
    });
    let of_server = Sums {
        messages: channels
            .iter()
            .filter_map(|(_, messages, _)| *messages)
            .sum(),
        voice_minutes: channels.iter().filter_map(|(.., voice)| *voice).sum(),
    };
    let totals = Totals {
        messages: now.messages,
        voice_minutes: now.voice_minutes,
        active_days: daily
            .iter()
            .filter(|day| day.messages > 0 || day.voice_minutes > 0)
            .count(),
        unique_authors_avg,
        avg_messages_per_day: one_decimal(now.messages as f64 / of.days as f64),
        peak_date_key: peak.map(|day| day.date_key.clone()),
        peak_messages: peak.map_or(0, |day| day.messages),
    };
    Ok(ShownActivity {
        daily,
        previous_daily,
        totals,
        previous,
        change: Changes {
            messages: change(now.messages, previous.messages),
            voice_minutes: change(now.voice_minutes, previous.voice_minutes),
        },
        share: ShareOfServer {
            messages_pct: percent(now.messages, of_server.messages),
            voice_pct: percent(now.voice_minutes, of_server.voice_minutes),
            rank,
            channel_count: channels.len(),
        },
    })
}

fn one_decimal(number: f64) -> f64 {
    rounded(number * 10.0) / 10.0
}
