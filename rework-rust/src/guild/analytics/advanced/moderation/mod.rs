//! What moderating costs and whether it works: the sanctions against the
//! messages, those who start again, who handles them, when and where from.
mod sources_and_ages;

use crate::advanced::moderation::sources_and_ages::ListedToxicSource;
use runique::prelude::Serialize;
use std::collections::BTreeMap;

use chrono::Datelike;
use chrono_tz::Tz;
use runique::prelude::{serde_json::Value, *};
use sea_orm::{Condition, ExprTrait, QueryTrait};

use super::{Reading, days_ago, key_days_ago, percent};
use crate::{reading::periods::day_of_key, rounded};
use entities_measures::guild_daily_stat as day;
use entities_sanctions::{
    ban_hygiene_record as ban,
    sanction::{self, SanctionType},
};
use sea_query::{Asterisk, Func, FunctionCall, JoinType, Query as Statement};
use sources_and_ages::{account_ages, toxic_sources};

const PRESSURE_DAYS: i64 = 84;

const READ_DAYS: i64 = 90;

/// A first warning is given this long to be followed by another sanction.
const RECENT_DAYS: i64 = 30;

const MOST_MODERATORS: u64 = 15;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownModeration {
    pub pressure: Vec<ShownPressure>,
    pub recidivism: ShownRecidivism,
    pub moderator_load: Vec<ListedModerator>,
    pub hot_hours: Vec<ListedHotHour>,
    pub account_age_buckets: Value,
    pub toxic_sources: Vec<ListedToxicSource>,
    pub cleanable_bans: u64,
}

pub async fn read(reading: &Reading<'_>, zone: Tz) -> Result<ShownModeration, DbErr> {
    let cleanable = ban::Entity::find()
        .filter(ban::Column::GuildId.eq(reading.data_id))
        .filter(ban::Column::UnbannedAt.is_null())
        .count(reading.db);
    let (pressure, recidivism, moderators, hours, ages, sources, cleanable) = tokio::try_join!(
        pressure(reading),
        recidivism(reading),
        moderators(reading),
        hot_hours(reading, zone),
        account_ages(reading),
        toxic_sources(reading),
        cleanable,
    )?;
    Ok(ShownModeration {
        pressure,
        recidivism,
        moderator_load: moderators,
        hot_hours: hours,
        account_age_buckets: ages,
        toxic_sources: sources,
        cleanable_bans: cleanable,
    })
}

#[derive(Serialize)]
pub struct ShownPressure {
    pub week: String,
    pub per1000: f64,
    pub sanctions: i64,
}

/// Week by week, the sanctions for a thousand messages.
async fn pressure(reading: &Reading<'_>) -> Result<Vec<ShownPressure>, DbErr> {
    let days: Vec<(String, i32, i32)> = day::Entity::find()
        .select_only()
        .columns([
            day::Column::DateKey,
            day::Column::SanctionsCount,
            day::Column::MessagesCount,
        ])
        .filter(day::Column::GuildId.eq(reading.guild_id))
        .filter(day::Column::DateKey.gte(key_days_ago(PRESSURE_DAYS)))
        .into_tuple()
        .all(reading.db)
        .await?;
    // One row a day, 85 at most: the ISO weeks are made here.
    let mut weeks: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for (date_key, sanctions, messages) in days {
        let Some(date) = day_of_key(&date_key) else {
            continue;
        };
        let week = date.iso_week();
        let sums = weeks
            .entry(format!("{:04}-{:02}", week.year(), week.week()))
            .or_default();
        sums.0 += i64::from(sanctions);
        sums.1 += i64::from(messages);
    }
    Ok(weeks
        .into_iter()
        .map(|(week, (sanctions, messages))| {
            let per_1000 = if messages > 0 {
                rounded(sanctions as f64 / messages as f64 * 100_000.0) / 100.0
            } else {
                0.0
            };
            ShownPressure {
                week,
                per1000: per_1000,
                sanctions,
            }
        })
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRecidivism {
    pub first_warned: i64,
    pub recidivists: i64,
    pub rate: Option<i64>,
    pub avg_days_to_next: Option<i64>,
}

/// Among those first warned one to three months ago, how many were
/// sanctioned again, and after how long.
async fn recidivism(reading: &Reading<'_>) -> Result<ShownRecidivism, DbErr> {
    let warned = sanction::Entity::find()
        .select_only()
        .column(sanction::Column::TargetUserId)
        .column_as(sanction::Column::CreatedAt.min(), "first_warned")
        .filter(sanction::Column::GuildId.eq(reading.data_id))
        .filter(sanction::Column::Kind.eq(SanctionType::Warn))
        .group_by(sanction::Column::TargetUserId)
        .having(
            sanction::Column::CreatedAt
                .min()
                .between(days_ago(READ_DAYS), days_ago(RECENT_DAYS)),
        )
        .into_query();
    let next = |column: sanction::Column| Expr::col(("next", column));
    let asked = Statement::select()
        .expr_as(Expr::col(("warned", "first_warned")), "first_warned")
        .expr_as(Func::min(next(sanction::Column::CreatedAt)), "again_at")
        .from_subquery(warned, "warned")
        .join_as(
            JoinType::LeftJoin,
            sanction::Entity,
            "next",
            Condition::all()
                .add(next(sanction::Column::GuildId).eq(reading.data_id))
                .add(
                    next(sanction::Column::TargetUserId)
                        .equals(("warned", sanction::Column::TargetUserId)),
                )
                .add(next(sanction::Column::CreatedAt).gt(Expr::col(("warned", "first_warned")))),
        )
        .add_group_by([
            Expr::col(("warned", sanction::Column::TargetUserId)),
            Expr::col(("warned", "first_warned")),
        ])
        .to_owned();
    let mut first_warned = 0;
    let mut waits: Vec<f64> = Vec::new();
    for row in reading.db.query_all(&asked).await? {
        let (warned_at, again_at): (NaiveDateTime, Option<NaiveDateTime>) =
            row.try_get_many_by_index()?;
        first_warned += 1;
        if let Some(again_at) = again_at {
            waits.push((again_at - warned_at).num_milliseconds() as f64 / 86_400_000.0);
        }
    }
    let again = i64::try_from(waits.len()).unwrap_or(0);
    let usual_wait = (again > 0).then(|| rounded(waits.iter().sum::<f64>() / again as f64) as i64);
    Ok(ShownRecidivism {
        first_warned,
        recidivists: again,
        rate: (first_warned > 0).then(|| percent(again, first_warned)),
        avg_days_to_next: usual_wait,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedModerator {
    pub user_id: String,
    pub tag: Option<String>,
    pub count: i64,
}

/// Who gives the most sanctions.
async fn moderators(reading: &Reading<'_>) -> Result<Vec<ListedModerator>, DbErr> {
    let rows: Vec<(String, Option<String>, i64)> = sanction::Entity::find()
        .select_only()
        .columns([
            sanction::Column::ModeratorUserId,
            sanction::Column::ModeratorTag,
        ])
        .column_as(sanction::Column::Id.count(), "given")
        .filter(sanction::Column::GuildId.eq(reading.data_id))
        .filter(sanction::Column::CreatedAt.gte(days_ago(READ_DAYS)))
        .group_by(sanction::Column::ModeratorUserId)
        .group_by(sanction::Column::ModeratorTag)
        .order_by_desc(sanction::Column::Id.count())
        .order_by_asc(sanction::Column::ModeratorUserId)
        .order_by_asc(sanction::Column::ModeratorTag)
        .limit(MOST_MODERATORS)
        .into_tuple()
        .all(reading.db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(user_id, tag, given)| ListedModerator {
            user_id,
            tag,
            count: given,
        })
        .collect())
}

#[derive(Serialize)]
pub struct ListedHotHour {
    pub dow: i64,
    pub hour: i64,
    pub count: i64,
}

/// The sanctions by day of the week, Monday first, and hour, at the reader's
/// wall clock.
async fn hot_hours(reading: &Reading<'_>, zone: Tz) -> Result<Vec<ListedHotHour>, DbErr> {
    let part = |name: &'static str| -> FunctionCall {
        let in_utc =
            Func::cust("timezone").args([Expr::val("UTC"), Expr::col(sanction::Column::CreatedAt)]);
        let local = Func::cust("timezone").args([Expr::val(zone.name()), in_utc.into()]);
        Func::cust("date_part").args([Expr::val(name), local.into()])
    };
    let rows: Vec<(f64, f64, i64)> = sanction::Entity::find()
        .select_only()
        .expr_as(part("isodow"), "weekday")
        .expr_as(part("hour"), "local_hour")
        .expr_as(Func::count(Expr::col(Asterisk)), "given")
        .filter(sanction::Column::GuildId.eq(reading.data_id))
        .filter(sanction::Column::CreatedAt.gte(days_ago(READ_DAYS)))
        .group_by(Expr::col("weekday"))
        .group_by(Expr::col("local_hour"))
        .into_tuple()
        .all(reading.db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(weekday, hour, given)| ListedHotHour {
            dow: weekday as i64,
            hour: hour as i64,
            count: given,
        })
        .collect())
}
