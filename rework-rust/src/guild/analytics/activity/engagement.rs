//! `GET /analytics/audience/engagement`: for each day, the members active
//! that day, over the week and over the month it ends.
use chrono::NaiveDate;
use runique::{
    axum::{body::Body, http},
    prelude::*,
    utils::aliases::ADb,
};
use sea_orm::Condition;
use sea_query::{ExprTrait, Func, JoinType, Order, Query as Statement};

use super::counters::rows;
use crate::{
    Asked, enter_paid_analysis, kept_if, kept_or_read,
    reading::{
        periods::{Range, ShownRange, days_long, each_day, key, start_of_day},
        scope::Scope,
    },
};
use base_bot::relay::forward_to_bot;
use base_web::response::Failure;
use entities_measures::member_daily_stat as stat;
use guild_core::access::InGuild;

/// Past three months, one point a week: each point reads thirty days again.
const MOST_DAILY_POINTS: i64 = 92;
const KEPT_SECONDS: u64 = 600;

/// The members active over a day, a week and a month.
type Active = (i64, i64, i64);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEngagement {
    pub range: ShownRange,
    pub step: i64,
    pub channel_ignored: bool,
    pub points: Vec<EngagementOfDay>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngagementOfDay {
    pub date_key: String,
    pub dau: i64,
    pub wau: i64,
    pub mau: i64,
    pub prev_dau: i64,
    pub prev_wau: i64,
    pub prev_mau: i64,
}

/// `GET /analytics/audience/engagement`. Filtered by role, tag or tenure, it
/// is the bot's to answer.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    if scope.is_by_group {
        return Ok(forward_to_bot(request).await);
    }
    let cache_key = format!(
        "guild:{guild_id}:analytics:audience:engagement:{}",
        scope.cache_key(&range)
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let step = if range.days > MOST_DAILY_POINTS { 7 } else { 1 };
        let points =
            |start: NaiveDate, end: NaiveDate| series(db, guild_id, &scope, start, end, step);
        let (now, before) = tokio::try_join!(
            points(range.start, range.end),
            points(range.previous_start, range.previous_end),
        )?;
        let points = now
            .into_iter()
            .enumerate()
            .map(|(place, (day, (of_day, of_week, of_month)))| {
                let (day_before, week_before, month_before) = before
                    .get(place)
                    .map(|(_, active)| *active)
                    .unwrap_or_default();
                EngagementOfDay {
                    date_key: day,
                    dau: of_day,
                    wau: of_week,
                    mau: of_month,
                    prev_dau: day_before,
                    prev_wau: week_before,
                    prev_mau: month_before,
                }
            })
            .collect();
        kept_if(
            &ShownEngagement {
                range: range.shown(),
                step,
                channel_ignored: scope.is_by_channel(),
                points,
            },
            scope.is_certain,
        )
    })
    .await
}

/// The active members every `step` days from `start` to `end`.
async fn series(
    db: &ADb,
    guild_id: &str,
    scope: &Scope,
    start: NaiveDate,
    end: NaiveDate,
    step: i64,
) -> Result<Vec<(String, Active)>, DbErr> {
    // Kept as text, the days are compared as text.
    let day_key = |days_before: i64| -> Expr {
        let day = Expr::col("day");
        let day = if days_before > 0 {
            day.sub(days_long(days_before))
        } else {
            day
        };
        Func::cust("to_char")
            .args([day, Expr::val("YYYY-MM-DD")])
            .into()
    };
    let of_stat = |column: stat::Column| Expr::col((stat::Entity, column));
    let members = || Func::count_distinct(of_stat(stat::Column::UserId));
    let that_day = Condition::all().add(of_stat(stat::Column::DateKey).eq(day_key(0)));
    let that_week = Condition::all().add(of_stat(stat::Column::DateKey).gte(day_key(6)));
    let was_active = Condition::any()
        .add(stat::Column::MessagesCount.gt(0))
        .add(stat::Column::VoiceMinutes.gt(0));
    let query = Statement::select()
        .expr_as(day_key(0), "day_key")
        .expr_as(members().filter(that_day), "of_day")
        .expr_as(members().filter(that_week), "of_week")
        .expr_as(members(), "of_month")
        .from_function(
            Func::cust("generate_series").args([
                Expr::val(start_of_day(start)),
                Expr::val(start_of_day(end)),
                days_long(step),
            ]),
            "day",
        )
        .join(
            JoinType::InnerJoin,
            stat::Entity,
            Condition::all()
                .add(stat::Column::GuildId.eq(guild_id))
                .add(of_stat(stat::Column::DateKey).gte(day_key(29)))
                .add(of_stat(stat::Column::DateKey).lte(day_key(0)))
                .add(was_active)
                .add(scope.of_members(of_stat(stat::Column::UserId))),
        )
        .group_by_col("day")
        .order_by("day", Order::Asc)
        .to_owned();
    let mut counts: HashMap<String, Active> = rows::<(String, i64, i64, i64)>(db, &query)
        .await?
        .into_iter()
        .map(|(day, of_day, of_week, of_month)| (day, (of_day, of_week, of_month)))
        .collect();
    let step = usize::try_from(step).unwrap_or(1);
    Ok(each_day(start, end)
        .into_iter()
        .step_by(step)
        .map(|day| {
            let day = key(day);
            let active = counts.remove(&day).unwrap_or_default();
            (day, active)
        })
        .collect())
}
