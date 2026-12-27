//! The curve of a period: by day, by half hour for a single day, by week
//! beyond three months.
use chrono::{Datelike, NaiveDate};
use chrono_tz::Tz;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use super::{super::rounded, period::Period};
use crate::{
    activity::activity_heatmap::slot_of,
    reading::periods::{day_of_key, key, moved},
};
use entities_measures::{guild_daily_stat as daily, guild_hourly_stat as hourly};

/// A reader's time zone brings into its days hours kept under the UTC day
/// before or after.
const ZONE_MARGIN: i64 = 1;
/// The hours of two days, the most a curve by half hour shows.
const MOST_HOURS: usize = 48;
const MOST_HOURS_READ: u64 = 96;

/// A point of the curve.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    date_key: String,
    messages: i64,
    voice_minutes: i64,
    voice_sessions: i64,
    members_joined: i64,
    members_left: i64,
    total_members: i64,
    online_members: i64,
    peak_online: i64,
    peak_voice: i64,
    sanctions: i64,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "daily::Entity")]
struct Day {
    date_key: String,
    messages_count: i32,
    voice_minutes: i32,
    voice_sessions_count: i32,
    members_joined: i32,
    members_left: i32,
    total_members: i32,
    online_members: i32,
    peak_online: i32,
    peak_voice: i32,
    sanctions_count: i32,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "hourly::Entity")]
struct Hour {
    date_key: String,
    hour: i32,
    messages_count: i32,
    voice_minutes: i32,
    joins_count: i32,
    leaves_count: i32,
    online_members: i32,
    voice_members: i32,
}

impl From<Day> for Point {
    fn from(day: Day) -> Self {
        Self {
            date_key: day.date_key,
            messages: day.messages_count.into(),
            voice_minutes: day.voice_minutes.into(),
            voice_sessions: day.voice_sessions_count.into(),
            members_joined: day.members_joined.into(),
            members_left: day.members_left.into(),
            total_members: day.total_members.into(),
            online_members: day.online_members.into(),
            peak_online: day.peak_online.into(),
            peak_voice: day.peak_voice.into(),
            sanctions: day.sanctions_count.into(),
        }
    }
}

/// The curve of `period`; `zone` places the half hours.
pub(super) async fn curve_of_period(
    db: &ADb,
    guild_id: &str,
    period: &Period,
    zone: Tz,
) -> Result<Vec<Point>, DbErr> {
    let (start, end) = (period.start.date(), period.end.date());
    if period.by_half_hour {
        return half_hours(db, guild_id, (start, end), zone).await;
    }
    let days = daily::Entity::find()
        .filter(daily::Column::GuildId.eq(guild_id))
        .filter(daily::Column::DateKey.gte(key(start)))
        .filter(daily::Column::DateKey.lte(key(end)))
        .order_by_asc(daily::Column::DateKey)
        .into_partial_model::<Day>()
        .all(db)
        .await?
        .into_iter()
        .map(Point::from);
    Ok(if period.by_week() {
        weeks(days)
    } else {
        days.collect()
    })
}

/// Each hour kept makes two points, which share what it counted.
async fn half_hours(
    db: &ADb,
    guild_id: &str,
    (start, end): (NaiveDate, NaiveDate),
    zone: Tz,
) -> Result<Vec<Point>, DbErr> {
    let mut hours = hourly::Entity::find()
        .filter(hourly::Column::GuildId.eq(guild_id))
        .filter(hourly::Column::DateKey.gte(key(moved(start, -ZONE_MARGIN))))
        .filter(hourly::Column::DateKey.lte(key(moved(end, ZONE_MARGIN))))
        .order_by_desc(hourly::Column::DateKey)
        .order_by_desc(hourly::Column::Hour)
        .limit(MOST_HOURS_READ)
        .into_partial_model::<Hour>()
        .all(db)
        .await?;
    hours.reverse();
    let placed: Vec<(Hour, String)> = hours
        .into_iter()
        .filter_map(|stat| {
            let hour = u32::try_from(stat.hour).ok()?;
            let instant = day_of_key(&stat.date_key)?.and_hms_opt(hour, 0, 0)?;
            let (day, _, hour) = slot_of(instant, zone);
            (start <= day && day <= end).then(|| (stat, format!("{} {hour:02}h", key(day))))
        })
        .collect();
    let skipped = placed.len().saturating_sub(MOST_HOURS);
    Ok(placed
        .iter()
        .skip(skipped)
        .flat_map(|(stat, hour)| {
            // The odd one goes to the first half.
            let half = |date_key: String, odd: i64| Point {
                date_key,
                messages: (i64::from(stat.messages_count) + odd) / 2,
                voice_minutes: (i64::from(stat.voice_minutes) + odd) / 2,
                members_joined: (i64::from(stat.joins_count) + odd) / 2,
                members_left: (i64::from(stat.leaves_count) + odd) / 2,
                online_members: stat.online_members.into(),
                peak_online: stat.online_members.into(),
                peak_voice: stat.voice_members.into(),
                ..Point::default()
            };
            [half(format!("{hour}00"), 1), half(format!("{hour}30"), 0)]
        })
        .collect())
}

/// `days`, from the oldest, gathered under the Monday of their week: what adds
/// up is added, the peaks keep the highest, the headcount the last.
fn weeks(days: impl Iterator<Item = Point>) -> Vec<Point> {
    let mut weeks: Vec<Point> = Vec::new();
    for day in days {
        let Some(date) = day_of_key(&day.date_key) else {
            continue;
        };
        let monday = moved(date, -i64::from(date.weekday().num_days_from_monday()));
        let monday = key(monday);
        if weeks.last().is_none_or(|week| week.date_key != monday) {
            weeks.push(Point {
                date_key: monday,
                ..Point::default()
            });
        }
        let Some(week) = weeks.last_mut() else {
            continue;
        };
        week.messages += day.messages;
        week.voice_minutes += day.voice_minutes;
        week.voice_sessions += day.voice_sessions;
        week.members_joined += day.members_joined;
        week.members_left += day.members_left;
        week.total_members = day.total_members;
        week.online_members = week.online_members.max(day.online_members);
        week.peak_online = week.peak_online.max(day.peak_online);
        week.peak_voice = week.peak_voice.max(day.peak_voice);
        week.sanctions += day.sanctions;
    }
    weeks
}

/// What the curve adds up to.
pub(super) struct Totals {
    pub messages: i64,
    pub voice: i64,
    pub joined: i64,
    pub left: i64,
    /// The second half against the first, in percent; 0 when the first is
    /// empty.
    pub messages_trend: i64,
}

impl Totals {
    pub fn of(points: &[Point], period: &Period) -> Self {
        let sum = |read: fn(&Point) -> i64| points.iter().map(read).sum::<i64>();
        let messages = sum(|point| point.messages);
        let middle = period.middle();
        let older: i64 = points
            .iter()
            .filter(|point| point.date_key < middle)
            .map(|point| point.messages)
            .sum();
        let recent = messages - older;
        let messages_trend = if older > 0 {
            rounded((recent - older) as f64 / older as f64 * 100.0) as i64
        } else {
            0
        };
        Self {
            messages,
            voice: sum(|point| point.voice_minutes),
            joined: sum(|point| point.members_joined),
            left: sum(|point| point.members_left),
            messages_trend,
        }
    }
}
