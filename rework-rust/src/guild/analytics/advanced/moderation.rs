//! What moderating costs and whether it works: the sanctions against the
//! messages, those who start again, who handles them, when and where from.
use std::collections::BTreeMap;

use chrono::Datelike;
use chrono_tz::Tz;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::{Condition, ExprTrait, QueryTrait};
use sea_query::{Asterisk, Func, FunctionCall, JoinType, Order, Query as Statement};

use super::{Reading, days_ago, key_days_ago, percent};
use crate::{
    entities::{
        ban_hygiene_record as ban, guild_daily_stat as day, member_invite as invite,
        member_profile as profile,
        sanction::{self, SanctionType},
    },
    guild::analytics::{
        periods::{day_of_key, days_long},
        rounded,
    },
};

const PRESSURE_DAYS: i64 = 84;
const READ_DAYS: i64 = 90;
/// A first warning is given this long to be followed by another sanction.
const RECENT_DAYS: i64 = 30;
const MOST_MODERATORS: u64 = 15;
const MOST_SOURCES: u64 = 10;
/// Below this many members, an invitation says nothing.
const FEWEST_INVITED: i64 = 3;

pub async fn read(reading: &Reading<'_>, zone: Tz) -> Result<Value, DbErr> {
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
    Ok(json!({
        "pressure": pressure,
        "recidivism": recidivism,
        "moderatorLoad": moderators,
        "hotHours": hours,
        "accountAgeBuckets": ages,
        "toxicSources": sources,
        "cleanableBans": cleanable,
    }))
}

/// Week by week, the sanctions for a thousand messages.
async fn pressure(reading: &Reading<'_>) -> Result<Vec<Value>, DbErr> {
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
            json!({ "week": week, "per1000": per_1000, "sanctions": sanctions })
        })
        .collect())
}

/// Among those first warned one to three months ago, how many were
/// sanctioned again, and after how long.
async fn recidivism(reading: &Reading<'_>) -> Result<Value, DbErr> {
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
    Ok(json!({
        "firstWarned": first_warned,
        "recidivists": again,
        "rate": (first_warned > 0).then(|| percent(again, first_warned)),
        "avgDaysToNext": usual_wait,
    }))
}

/// Who gives the most sanctions.
async fn moderators(reading: &Reading<'_>) -> Result<Vec<Value>, DbErr> {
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
        .map(|(user_id, tag, given)| json!({ "userId": user_id, "tag": tag, "count": given }))
        .collect())
}

/// The sanctions by day of the week, Monday first, and hour, at the reader's
/// wall clock.
async fn hot_hours(reading: &Reading<'_>, zone: Tz) -> Result<Vec<Value>, DbErr> {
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
        .map(|(weekday, hour, given)| {
            json!({ "dow": weekday as i64, "hour": hour as i64, "count": given })
        })
        .collect())
}

/// The sanctions by the age the member's account had.
async fn account_ages(reading: &Reading<'_>) -> Result<Value, DbErr> {
    let given_at = || Expr::col((sanction::Entity, sanction::Column::CreatedAt));
    let count = || Func::count(Expr::col(Asterisk));
    let younger_than = |days: i64| {
        let young = Expr::col((profile::Entity, profile::Column::AccountCreatedAt))
            .gt(given_at().sub(days_long(days)));
        count().filter(Condition::all().add(young))
    };
    // Each count holds the younger ones: the difference is the bracket.
    let asked = Statement::select()
        .expr_as(younger_than(30), "a_month")
        .expr_as(younger_than(180), "six_months")
        .expr_as(younger_than(365), "a_year")
        .expr_as(count(), "given")
        .from(sanction::Entity)
        .join(
            JoinType::InnerJoin,
            profile::Entity,
            Condition::all()
                .add(
                    Expr::col((profile::Entity, profile::Column::GuildId))
                        .equals((sanction::Entity, sanction::Column::GuildId)),
                )
                .add(
                    Expr::col((profile::Entity, profile::Column::UserId))
                        .equals((sanction::Entity, sanction::Column::TargetUserId)),
                ),
        )
        .and_where(sanction::Column::GuildId.eq(reading.data_id))
        .and_where(sanction::Column::CreatedAt.gte(days_ago(READ_DAYS)))
        .and_where(profile::Column::AccountCreatedAt.is_not_null())
        .to_owned();
    let counts: (i64, i64, i64, i64) = match reading.db.query_one(&asked).await? {
        Some(row) => row.try_get_many_by_index()?,
        None => Default::default(),
    };
    let (a_month, six_months, a_year, all) = counts;
    Ok(json!({
        "<30j": a_month,
        "30-180j": six_months - a_month,
        "180j-1an": a_year - six_months,
        "1an+": all - a_year,
    }))
}

/// The invitations whose members get sanctioned the most.
async fn toxic_sources(reading: &Reading<'_>) -> Result<Vec<Value>, DbErr> {
    let of_invite = |column: invite::Column| Expr::col((invite::Entity, column));
    let of_sanction = |column: sanction::Column| Expr::col((sanction::Entity, column));
    let invited = || Func::count_distinct(of_invite(invite::Column::UserId));
    let sanctioned = || Func::count_distinct(of_sanction(sanction::Column::TargetUserId));
    let asked = Statement::select()
        .column((invite::Entity, invite::Column::InviteCode))
        .expr_as(invited(), "invited")
        .expr_as(sanctioned(), "sanctioned")
        .from(invite::Entity)
        .join(
            JoinType::LeftJoin,
            sanction::Entity,
            Condition::all()
                .add(of_sanction(sanction::Column::GuildId).eq(reading.data_id))
                .add(
                    of_sanction(sanction::Column::TargetUserId)
                        .equals((invite::Entity, invite::Column::UserId)),
                )
                .add(
                    of_sanction(sanction::Column::CreatedAt)
                        .gte(of_invite(invite::Column::JoinedAt)),
                ),
        )
        .and_where(invite::Column::GuildId.eq(reading.guild_id))
        .and_where(invite::Column::JoinedAt.gte(days_ago(READ_DAYS)))
        .group_by_col((invite::Entity, invite::Column::InviteCode))
        .and_having(Expr::expr(invited()).gte(FEWEST_INVITED))
        .order_by_expr(
            Expr::expr(sanctioned())
                .cast_as("double precision")
                .div(invited()),
            Order::Desc,
        )
        .order_by_expr(of_invite(invite::Column::InviteCode), Order::Asc)
        .limit(MOST_SOURCES)
        .to_owned();
    reading
        .db
        .query_all(&asked)
        .await?
        .iter()
        .map(|row| {
            let (code, invited, sanctioned): (Option<String>, i64, i64) =
                row.try_get_many_by_index()?;
            Ok(json!({
                "inviteCode": code.as_deref().unwrap_or("inconnu"),
                "invited": invited,
                "sanctioned": sanctioned,
                "ratePct": percent(sanctioned, invited),
            }))
        })
        .collect()
}
