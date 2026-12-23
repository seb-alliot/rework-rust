//! Who leaves, who is about to, and how the newcomers settle in.
use chrono::{NaiveTime, TimeDelta};
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::{Condition, ExprTrait, QueryTrait};
use sea_query::{Asterisk, Func, JoinType, Query as Statement};

use super::{Reading, days_ago, key_days_ago, median, percent, profiles};
use crate::{
    entities::{member_daily_stat as stat, member_profile as profile},
    guild::analytics::{
        periods::{day_of_key, days_long},
        rounded,
    },
};

const LEAVING_DAYS: i64 = 90;
const ARRIVAL_DAYS: i64 = 30;
/// Active this many days of the last thirty, a member is a regular.
const REGULAR_DAYS: i64 = 5;
const MOST_AT_RISK: u64 = 25;

pub async fn read(reading: &Reading<'_>) -> Result<Value, DbErr> {
    let (tenures, at_risk, delays, (joined, completed)) = tokio::try_join!(
        tenures(reading),
        at_risk(reading),
        first_message_delays(reading),
        onboarding(reading),
    )?;
    Ok(json!({
        "churnByTenure": tenures,
        "atRisk": at_risk,
        "onboarding": {
            "medianFirstMessageHours": median(delays),
            "joined30d": joined,
            "completed30d": completed,
            "completionRate": (joined > 0).then(|| percent(completed, joined)),
        },
    }))
}

/// The departures by how long the member had been there.
async fn tenures(reading: &Reading<'_>) -> Result<Value, DbErr> {
    let count = || Func::count(Expr::col(Asterisk));
    let within = |days: i64| {
        let stayed =
            Expr::col(profile::Column::GuildLeftAt).sub(Expr::col(profile::Column::GuildJoinedAt));
        count().filter(Condition::all().add(stayed.lt(days_long(days))))
    };
    // Each count holds the shorter ones: the difference is the bracket.
    let counts: Option<(i64, i64, i64, i64)> = profile::Entity::find()
        .select_only()
        .expr_as(within(7), "a_week")
        .expr_as(within(30), "a_month")
        .expr_as(within(90), "three_months")
        .expr_as(count(), "departures")
        .filter(profile::Column::GuildId.eq(reading.data_id))
        .filter(profile::Column::GuildLeftAt.gte(days_ago(LEAVING_DAYS)))
        .filter(profile::Column::GuildJoinedAt.is_not_null())
        .filter(profile::Column::IsBot.eq(false))
        .into_tuple()
        .one(reading.db)
        .await?;
    let (a_week, a_month, three_months, all) = counts.unwrap_or_default();
    Ok(json!({
        "<7j": a_week,
        "7-30j": a_month - a_week,
        "30-90j": three_months - a_month,
        "90j+": all - three_months,
    }))
}

/// The regulars still on the server who said nothing for a week.
async fn at_risk(reading: &Reading<'_>) -> Result<Vec<Value>, DbErr> {
    let silent: Vec<(String, i64, String)> = stat::Entity::find()
        .select_only()
        .column(stat::Column::UserId)
        .column_as(stat::Column::DateKey.count(), "active_days")
        .column_as(stat::Column::DateKey.max(), "last_active")
        .filter(stat::Column::GuildId.eq(reading.guild_id))
        .filter(stat::Column::DateKey.gte(key_days_ago(30)))
        .group_by(stat::Column::UserId)
        .having(stat::Column::DateKey.count().gte(REGULAR_DAYS))
        .having(stat::Column::DateKey.max().lt(key_days_ago(7)))
        .order_by_desc(stat::Column::DateKey.count())
        .order_by_asc(stat::Column::UserId)
        .limit(MOST_AT_RISK)
        .into_tuple()
        .all(reading.db)
        .await?;
    let ids: Vec<&str> = silent.iter().map(|(id, ..)| id.as_str()).collect();
    let known = profiles(reading, &ids, true).await?;
    Ok(silent
        .iter()
        .filter_map(|(user_id, days, last)| {
            let profile = known.get(user_id)?;
            Some(json!({
                "userId": user_id,
                "name": profile.name.as_ref().unwrap_or(user_id),
                "avatarUrl": profile.avatar_url,
                "activeDays30": days,
                "lastActive": last,
            }))
        })
        .collect())
}

/// For each newcomer who wrote, the hours before their first day of
/// activity, counted at its noon.
async fn first_message_delays(reading: &Reading<'_>) -> Result<Vec<i64>, DbErr> {
    let arrived = |column: profile::Column| Expr::col(("newcomer", column));
    // Only the newcomers' days are read, not those of the whole server.
    let newcomers = profile::Entity::find()
        .select_only()
        .columns([profile::Column::UserId, profile::Column::GuildJoinedAt])
        .filter(profile::Column::GuildId.eq(reading.data_id))
        .filter(profile::Column::GuildJoinedAt.gte(days_ago(ARRIVAL_DAYS)))
        .filter(profile::Column::IsBot.eq(false))
        .into_query();
    let reading_days = Statement::select()
        .expr_as(arrived(profile::Column::GuildJoinedAt), "joined_at")
        .expr_as(
            Func::min(Expr::col(("active", stat::Column::DateKey))),
            "first_day",
        )
        .from_subquery(newcomers, "newcomer")
        .join_as(
            JoinType::InnerJoin,
            stat::Entity,
            "active",
            Condition::all()
                .add(Expr::col(("active", stat::Column::GuildId)).eq(reading.guild_id))
                .add(
                    Expr::col(("active", stat::Column::UserId))
                        .equals(("newcomer", profile::Column::UserId)),
                ),
        )
        .group_by_columns([
            ("newcomer", profile::Column::UserId),
            ("newcomer", profile::Column::GuildJoinedAt),
        ])
        .to_owned();
    let mut delays = Vec::new();
    for row in reading.db.query_all(&reading_days).await? {
        let (joined_at, first_day): (NaiveDateTime, String) = row.try_get_many_by_index()?;
        let Some(first_day) = day_of_key(&first_day) else {
            continue;
        };
        // Someone back on the server was active before this arrival.
        if first_day < joined_at.date() {
            continue;
        }
        let noon = first_day.and_time(NaiveTime::MIN) + TimeDelta::hours(12);
        let hours = (noon - joined_at).num_milliseconds() as f64 / 3_600_000.0;
        delays.push(rounded(hours).max(0.0) as i64);
    }
    Ok(delays)
}

/// The arrivals of the month, and those who went through Discord's welcome.
async fn onboarding(reading: &Reading<'_>) -> Result<(i64, i64), DbErr> {
    let counts = profile::Entity::find()
        .select_only()
        .column_as(profile::Column::Id.count(), "joined")
        .column_as(profile::Column::OnboardingCompletedAt.count(), "completed")
        .filter(profile::Column::GuildId.eq(reading.data_id))
        .filter(profile::Column::IsBot.eq(false))
        .filter(profile::Column::GuildJoinedAt.gte(days_ago(ARRIVAL_DAYS)))
        .into_tuple()
        .one(reading.db)
        .await?;
    Ok(counts.unwrap_or_default())
}
