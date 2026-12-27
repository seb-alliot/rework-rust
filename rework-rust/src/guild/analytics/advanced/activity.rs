//! How busy the server is: its active members by day, week and month, its
//! last thirty days against the thirty before, and its records.
use runique::prelude::*;
use sea_orm::{Condition, DerivePartialModel};
use sea_query::Func;

use super::{Reading, change, key_days_ago, percent};
use crate::rounded;
use entities_measures::{guild_daily_stat as day, member_daily_stat as stat};

/// What a day held.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "day::Entity")]
struct Day {
    date_key: String,
    messages_count: i32,
    voice_minutes: i32,
    members_joined: i32,
    members_left: i32,
    reactions_count: i32,
    active_members: i32,
}

/// What thirty days add up to.
#[derive(Default)]
struct Period {
    messages: i64,
    voice: i64,
    joins: i64,
    leaves: i64,
    reactions: i64,
    /// The active members of a usual day.
    active: f64,
}

impl Period {
    fn of(days: &[&Day]) -> Self {
        let sum = |of: fn(&Day) -> i32| -> i64 { days.iter().map(|day| i64::from(of(day))).sum() };
        Self {
            messages: sum(|day| day.messages_count),
            voice: sum(|day| day.voice_minutes),
            joins: sum(|day| day.members_joined),
            leaves: sum(|day| day.members_left),
            reactions: sum(|day| day.reactions_count),
            active: sum(|day| day.active_members) as f64 / days.len().max(1) as f64,
        }
    }
}

#[derive(Serialize)]
pub struct ActivityOfDay {
    pub date: String,
    pub value: i32,
}

#[derive(Serialize)]
pub struct ShownActivity {
    pub dau: i64,
    pub wau: i64,
    pub mau: i64,
    pub stickiness: i64,
    pub engagement: ShownEngagement,
    pub comparison: ComparedMonths,
    pub records: ShownRecords,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEngagement {
    pub messages_per_active: i64,
    pub voice_share: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparedMonths {
    pub avg_active_members: Compared,
    pub joins: Compared,
    pub leaves: Compared,
    pub messages: Compared,
    pub reactions: Compared,
    pub voice_minutes: Compared,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compared {
    pub current: i64,
    pub previous: i64,
    pub change_pct: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRecords {
    pub messages: Option<ActivityOfDay>,
    pub peak_online: Option<ActivityOfDay>,
    pub peak_voice: Option<ActivityOfDay>,
}

pub async fn read(reading: &Reading<'_>) -> Result<ShownActivity, DbErr> {
    let db = reading.db;
    let (last_30, last_60) = (key_days_ago(30), key_days_ago(60));
    // One row a day over two months: they are added up here.
    let days = day::Entity::find()
        .filter(day::Column::GuildId.eq(reading.guild_id))
        .filter(day::Column::DateKey.gte(last_60))
        .into_partial_model::<Day>()
        .all(db);
    let highest = |column: day::Column| {
        day::Entity::find()
            .select_only()
            .columns([day::Column::DateKey, column])
            .filter(day::Column::GuildId.eq(reading.guild_id))
            .order_by_desc(column)
            .order_by_asc(day::Column::DateKey)
            .into_tuple::<(String, i32)>()
            .one(db)
    };
    let (active, days, messages, voice, online) = tokio::try_join!(
        active_members(reading),
        days,
        highest(day::Column::MessagesCount),
        highest(day::Column::PeakVoice),
        highest(day::Column::PeakOnline),
    )?;

    let (dau, wau, mau) = active;
    let (now, before): (Vec<_>, Vec<_>) = days.iter().partition(|day| day.date_key >= last_30);
    let (now, before) = (Period::of(&now), Period::of(&before));
    let compared = |now: i64, before: i64| Compared {
        current: now,
        previous: before,
        change_pct: change(now as f64, before as f64),
    };
    let record =
        |best: Option<(String, i32)>| best.map(|(date, value)| ActivityOfDay { date, value });
    let of_active = |count: i64| if mau > 0 { count } else { 0 };
    let written_and_spoken = now.messages + now.voice;
    Ok(ShownActivity {
        dau,
        wau,
        mau,
        stickiness: of_active(percent(dau, mau)),
        engagement: ShownEngagement {
            messages_per_active: of_active(rounded(now.messages as f64 / mau as f64) as i64),
            voice_share: if written_and_spoken > 0 {
                percent(now.voice, written_and_spoken)
            } else {
                0
            },
        },
        comparison: ComparedMonths {
            avg_active_members: Compared {
                current: rounded(now.active) as i64,
                previous: rounded(before.active) as i64,
                change_pct: change(now.active, before.active),
            },
            joins: compared(now.joins, before.joins),
            leaves: compared(now.leaves, before.leaves),
            messages: compared(now.messages, before.messages),
            reactions: compared(now.reactions, before.reactions),
            voice_minutes: compared(now.voice, before.voice),
        },
        records: ShownRecords {
            messages: record(messages),
            peak_online: record(online),
            peak_voice: record(voice),
        },
    })
}

/// The members active since yesterday, over a week and over a month, in one
/// reading of the month.
async fn active_members(reading: &Reading<'_>) -> Result<(i64, i64, i64), DbErr> {
    let members = || Func::count_distinct(Expr::col(stat::Column::UserId));
    let since = |days: i64| Condition::all().add(stat::Column::DateKey.gte(key_days_ago(days)));
    let counts = stat::Entity::find()
        .select_only()
        .expr_as(members().filter(since(1)), "of_a_day")
        .expr_as(members().filter(since(7)), "of_a_week")
        .expr_as(members(), "of_a_month")
        .filter(stat::Column::GuildId.eq(reading.guild_id))
        .filter(since(30))
        .into_tuple()
        .one(reading.db)
        .await?;
    Ok(counts.unwrap_or_default())
}
