//! Who stays: the arrivals of each week, those who come back after a long
//! silence, and what each invitation leaves.
use chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::prelude::*;
use sea_orm::{Condition, ExprTrait, QueryTrait};
use sea_query::{
    Asterisk, Func, Order, PgDateTruncUnit, Query as Statement, extension::postgres::PgFunc,
};

use super::{Reading, days_ago, key_days_ago, percent};
use crate::reading::periods::days_long;
use base::common::database::db::now;
use entities_measures::{member_daily_stat as stat, member_invite as invite};
use entities_servers::member_profile as profile;

const COHORT_DAYS: i64 = 84;
const SOURCE_DAYS: i64 = 90;
const MOST_SOURCES: u64 = 10;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRetention {
    pub cohorts: Vec<ShownCohort>,
    pub returning_members: i64,
    pub retention_by_source: Vec<ListedSource>,
}

pub async fn read(reading: &Reading<'_>) -> Result<ShownRetention, DbErr> {
    let (cohorts, returning, sources) =
        tokio::try_join!(cohorts(reading), returning(reading), sources(reading))?;
    Ok(ShownRetention {
        cohorts,
        returning_members: returning,
        retention_by_source: sources,
    })
}

#[derive(Serialize)]
pub struct ShownCohort {
    pub week: String,
    pub joined: i64,
    pub d1: Option<i64>,
    pub d7: Option<i64>,
    pub d30: Option<i64>,
}

/// Week by week, the share of the arrivals still there a day, a week and a
/// month later; `null` for a week too recent to tell.
async fn cohorts(reading: &Reading<'_>) -> Result<Vec<ShownCohort>, DbErr> {
    let joined_at = || Expr::col(profile::Column::GuildJoinedAt);
    let count = || Func::count(Expr::col(Asterisk));
    let stayed = |days: i64| {
        Condition::any()
            .add(profile::Column::GuildLeftAt.is_null())
            .add(Expr::col(profile::Column::GuildLeftAt).gt(joined_at().add(days_long(days))))
    };
    let stayed_long = |days: i64| {
        Condition::all()
            .add(stayed(days))
            .add(profile::Column::GuildJoinedAt.lte(days_ago(days)))
    };
    // Grouped by its name: the unit of `date_trunc` is a parameter, which
    // would make two expressions of it.
    let rows = profile::Entity::find()
        .select_only()
        .expr_as(
            PgFunc::date_trunc(PgDateTruncUnit::Week, joined_at()),
            "week",
        )
        .expr_as(count(), "joined")
        .expr_as(count().filter(stayed(1)), "stayed_a_day")
        .expr_as(count().filter(stayed_long(7)), "stayed_a_week")
        .expr_as(count().filter(stayed_long(30)), "stayed_a_month")
        .filter(profile::Column::GuildId.eq(reading.data_id))
        .filter(profile::Column::GuildJoinedAt.gte(days_ago(COHORT_DAYS)))
        .filter(profile::Column::IsBot.eq(false))
        .group_by(Expr::col("week"))
        .order_by(Expr::col("week"), Order::Asc)
        .into_tuple::<(NaiveDateTime, i64, i64, i64, i64)>()
        .all(reading.db)
        .await?;

    let now = now();
    Ok(rows
        .into_iter()
        .map(|(week, joined, a_day, a_week, a_month)| {
            let share = |stayed: i64, days: i64| {
                (joined > 0 && week <= now - TimeDelta::days(days)).then(|| percent(stayed, joined))
            };
            ShownCohort {
                week: week.format("%Y-%m-%d").to_string(),
                joined,
                d1: share(a_day, 0),
                d7: share(a_week, 7),
                d30: share(a_month, 30),
            }
        })
        .collect())
}

/// How many were active this week after thirty days of silence at least.
async fn returning(reading: &Reading<'_>) -> Result<i64, DbErr> {
    let recent = stat::Entity::find()
        .select_only()
        .column(stat::Column::UserId)
        .column_as(stat::Column::DateKey.min(), "return_day")
        .filter(stat::Column::GuildId.eq(reading.guild_id))
        .filter(stat::Column::DateKey.gte(key_days_ago(7)))
        .group_by(stat::Column::UserId)
        .into_query();
    let return_day = || Expr::col(("recent", "return_day"));
    let day_form = "YYYY-MM-DD";
    let long_before = Func::cust("to_char").args([
        Expr::expr(Func::cust("to_date").args([return_day(), Expr::val(day_form)]))
            .sub(days_long(30)),
        Expr::val(day_form),
    ]);
    let last_before = stat::Entity::find()
        .select_only()
        .expr(Expr::val(1))
        .filter(stat::Column::GuildId.eq(reading.guild_id))
        .filter(
            Expr::col((stat::Entity, stat::Column::UserId))
                .equals(("recent", stat::Column::UserId)),
        )
        .filter(Expr::col((stat::Entity, stat::Column::DateKey)).lt(return_day()))
        .having(stat::Column::DateKey.max().lt(long_before))
        .into_query();
    let counting = Statement::select()
        .expr_as(Func::count(Expr::col(Asterisk)), "found")
        .from_subquery(recent, "recent")
        .and_where(Expr::exists(last_before))
        .to_owned();
    match reading.db.query_one(&counting).await? {
        Some(row) => row.try_get("", "found"),
        None => Ok(0),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedSource {
    pub invite_code: String,
    pub inviter_tag: Option<String>,
    pub joined: i64,
    pub retention_rate: i64,
}

/// The ten invitations that brought the most members, and the share of them
/// still there.
async fn sources(reading: &Reading<'_>) -> Result<Vec<ListedSource>, DbErr> {
    let count = || Func::count(Expr::col(Asterisk));
    let still_there = Condition::all().add(invite::Column::LeftAt.is_null());
    let rows = invite::Entity::find()
        .select_only()
        .column(invite::Column::InviteCode)
        .column_as(invite::Column::InviterTag.max(), "inviter")
        .expr_as(count(), "joined")
        .expr_as(count().filter(still_there), "stayed")
        .filter(invite::Column::GuildId.eq(reading.guild_id))
        .filter(invite::Column::JoinedAt.gte(days_ago(SOURCE_DAYS)))
        .group_by(invite::Column::InviteCode)
        .order_by(Expr::col("joined"), Order::Desc)
        .order_by_asc(invite::Column::InviteCode)
        .limit(MOST_SOURCES)
        .into_tuple::<(Option<String>, Option<String>, i64, i64)>()
        .all(reading.db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(code, inviter, joined, stayed)| ListedSource {
            invite_code: code.as_deref().unwrap_or("inconnu").to_string(),
            inviter_tag: inviter,
            joined,
            retention_rate: percent(stayed, joined),
        })
        .collect())
}
