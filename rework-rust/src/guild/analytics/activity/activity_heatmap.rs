//! `GET /analytics/heatmap`: for each day of the week and each hour, the
//! usual messages, voice minutes, active members, arrivals and departures.
//!
//! The counters are kept by UTC hour. A grid of days and hours means nothing
//! until it is read at the wall clock of who looks at it: each hour is moved
//! to the time zone asked, the server's by default.
use chrono::{Datelike, LocalResult, NaiveDate, NaiveTime, TimeDelta, TimeZone, Timelike};
use chrono_tz::Tz;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use crate::{
    Asked, enter_to_read,
    reading::periods::{
        day_at_head, day_of_key, days_asked, days_between, key, moved, text_asked, today,
    },
    rounded,
};
use base::common::{database::db::read_column, web::response::Failure};
use entities_measures::{guild_daily_stat as daily, guild_hourly_stat as hourly};
use entities_servers::{guild, member_profile as profile};
use guild_core::{access::InGuild, network::data_server};

const USUAL_DAYS: i64 = 30;
/// A reader's time zone brings into its days hours kept under the UTC day
/// before or after: one more day is read on each side.
const ZONE_MARGIN: i64 = 1;

/// What one hour of one day of the week adds up to.
#[derive(Clone, Copy, Default)]
struct Slot {
    messages: f64,
    voice: f64,
    active: f64,
    joins: f64,
    leaves: f64,
}

type Grid = [[Slot; 24]; 7];

/// Who reads, and through which time zone.
struct Reading<'a> {
    guild_id: &'a str,
    data_id: &'a str,
    zone: Tz,
}

/// `GET /analytics/heatmap?days=&startDate=&endDate=&tz=&compare=`. With
/// `compare=1` the grid of the days just before follows, as long.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let days = days_asked(&asked, "days", USUAL_DAYS, 1, 365);
    // A date that can't be read counts as none: the bot answered 500.
    let end = text_asked(&asked, "endDate")
        .and_then(day_at_head)
        .unwrap_or_else(today);
    let start = text_asked(&asked, "startDate")
        .and_then(day_at_head)
        .unwrap_or_else(|| moved(end, -days));

    let zone = reading_zone(db, &member.guild_id, text_asked(&asked, "tz")).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let reading = Reading {
        guild_id: &member.guild_id,
        data_id: &data_id,
        zone,
    };
    let grid = grid_of(db, &reading, start, end).await?;
    if asked.get("compare").is_none_or(|compare| compare != "1") {
        return Ok(Json(grid).into_response());
    }

    let span = (end - start).num_days();
    let end_before = moved(start, -1);
    let start_before = moved(end_before, -span);
    let before = grid_of(db, &reading, start_before, end_before).await?;
    Ok(Json(json!({
        "current": grid,
        "previous": before,
        "timezone": zone.name(),
        "range": {
            "start": key(start),
            "end": key(end),
            "prevStart": key(start_before),
            "prevEnd": key(end_before),
        },
    }))
    .into_response())
}

/// The time zone asked when it exists, otherwise the server's, Paris for a
/// server that has none left.
pub async fn reading_zone(db: &ADb, guild_id: &str, asked: Option<&str>) -> Result<Tz, DbErr> {
    if let Some(zone) = asked.and_then(|name| name.parse::<Tz>().ok()) {
        return Ok(zone);
    }
    let saved: Option<String> =
        read_column::<guild::Entity, _>(db, guild::Column::Timezone, (guild::Column::Id, guild_id))
            .await?;
    Ok(saved
        .and_then(|name| name.parse().ok())
        .unwrap_or(Tz::Europe__Paris))
}

/// The instant `day` starts at in `zone`, in UTC. Where the clocks jump over
/// midnight the day starts after the jump; where midnight comes twice, at
/// the second one.
fn start_of(day: NaiveDate, zone: Tz) -> NaiveDateTime {
    let midnight = day.and_time(NaiveTime::MIN);
    match zone.from_local_datetime(&midnight) {
        LocalResult::Single(start) => start.naive_utc(),
        LocalResult::Ambiguous(_, later) => later.naive_utc(),
        LocalResult::None => zone
            .from_local_datetime(&(midnight + TimeDelta::hours(1)))
            .earliest()
            .map_or(midnight, |start| start.naive_utc()),
    }
}

/// The day of the week, Sunday first, and the hour of a UTC instant in `zone`.
pub fn slot_of(instant: NaiveDateTime, zone: Tz) -> (NaiveDate, usize, usize) {
    let local = zone.from_utc_datetime(&instant);
    let weekday = local.weekday().num_days_from_sunday() as usize;
    (local.date_naive(), weekday, local.hour() as usize)
}

/// The grid of the days from `start` to `end`, as `zone` counts them: each
/// slot is what a usual such day of the week sees at that hour.
async fn grid_of(
    db: &ADb,
    reading: &Reading<'_>,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<Value, DbErr> {
    let zone = reading.zone;
    let hours = hourly::Entity::find()
        .filter(hourly::Column::GuildId.eq(reading.guild_id))
        .filter(hourly::Column::DateKey.gte(key(moved(start, -ZONE_MARGIN))))
        .filter(hourly::Column::DateKey.lte(key(moved(end, ZONE_MARGIN))))
        .order_by_asc(hourly::Column::DateKey)
        .order_by_asc(hourly::Column::Hour)
        .all(db)
        .await?;
    // Each hour at the reader's wall clock; those that fall outside the days
    // asked are left out.
    let placed: Vec<(&hourly::Model, usize, usize)> = hours
        .iter()
        .filter_map(|stat| {
            let hour = u32::try_from(stat.hour).ok()?;
            let instant = day_of_key(&stat.date_key)?.and_hms_opt(hour, 0, 0)?;
            let (day, weekday, hour) = slot_of(instant, zone);
            (start <= day && day <= end).then_some((stat, weekday, hour))
        })
        .collect();

    let mut grid: Grid = [[Slot::default(); 24]; 7];
    for (stat, weekday, hour) in &placed {
        let slot = &mut grid[*weekday][*hour];
        slot.messages += f64::from(stat.messages_count);
        slot.voice += f64::from(stat.voice_minutes);
        slot.active += f64::from(stat.active_members);
    }

    // Arrivals and departures: the members' own dates first, then the hourly
    // counters, then the daily ones spread over the day.
    let first_instant = start_of(start, zone);
    let after_last = start_of(moved(end, 1), zone);
    let moves = |date: profile::Column| {
        profile::Entity::find()
            .select_only()
            .column(date)
            .filter(profile::Column::GuildId.eq(reading.data_id))
            .filter(profile::Column::IsBot.eq(false))
            .filter(date.gte(first_instant))
            .filter(date.lt(after_last))
            .into_tuple::<Option<NaiveDateTime>>()
            .all(db)
    };
    let (joined, left) = tokio::try_join!(
        moves(profile::Column::GuildJoinedAt),
        moves(profile::Column::GuildLeftAt),
    )?;
    let mut moved_members = joined.len() + left.len();
    if moved_members > 0 {
        for at in joined.iter().flatten() {
            let (_, weekday, hour) = slot_of(*at, zone);
            grid[weekday][hour].joins += 1.0;
        }
        for at in left.iter().flatten() {
            let (_, weekday, hour) = slot_of(*at, zone);
            grid[weekday][hour].leaves += 1.0;
        }
    } else {
        for (stat, weekday, hour) in &placed {
            let slot = &mut grid[*weekday][*hour];
            slot.joins += f64::from(stat.joins_count);
            slot.leaves += f64::from(stat.leaves_count);
            moved_members += usize::try_from(stat.joins_count + stat.leaves_count).unwrap_or(0);
        }
    }
    if moved_members == 0 {
        let moved_at_all = Condition::any()
            .add(daily::Column::MembersJoined.gt(0))
            .add(daily::Column::MembersLeft.gt(0));
        let days: Vec<(String, i32, i32)> = daily::Entity::find()
            .select_only()
            .columns([
                daily::Column::DateKey,
                daily::Column::MembersJoined,
                daily::Column::MembersLeft,
            ])
            .filter(daily::Column::GuildId.eq(reading.guild_id))
            .filter(daily::Column::DateKey.gte(key(start)))
            .filter(daily::Column::DateKey.lte(key(end)))
            .filter(moved_at_all)
            .into_tuple()
            .all(db)
            .await?;
        for (day_key, joins, leaves) in &days {
            let Some(day) = day_of_key(day_key) else {
                continue;
            };
            let weekday = day.weekday().num_days_from_sunday() as usize;
            for slot in &mut grid[weekday] {
                slot.joins += f64::from(*joins) / 24.0;
                slot.leaves += f64::from(*leaves) / 24.0;
            }
        }
    }

    // How many of each day of the week the period holds.
    let mut same_weekdays = [0_u32; 7];
    for index in 0..days_between(start, end).max(0) {
        let weekday = moved(start, index).weekday().num_days_from_sunday() as usize;
        same_weekdays[weekday] += 1;
    }
    let one_decimal = |number: f64| rounded(number * 10.0) / 10.0;
    let mut shown = Map::new();
    for (weekday, hours) in grid.iter().enumerate() {
        let among = f64::from(same_weekdays[weekday].max(1));
        let mut by_hour = Map::new();
        for (hour, slot) in hours.iter().enumerate() {
            let joins = one_decimal(slot.joins / among);
            let leaves = one_decimal(slot.leaves / among);
            let usual = json!({
                "messages": rounded(slot.messages / among) as i64,
                "voice": rounded(slot.voice / among) as i64,
                "active": rounded(slot.active / among) as i64,
                "joins": joins,
                "leaves": leaves,
                "net": one_decimal(joins - leaves),
            });
            by_hour.insert(hour.to_string(), usual);
        }
        shown.insert(weekday.to_string(), Value::Object(by_hour));
    }
    Ok(Value::Object(shown))
}
