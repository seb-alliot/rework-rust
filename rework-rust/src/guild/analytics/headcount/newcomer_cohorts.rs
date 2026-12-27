//! `GET /analytics/audience/cohorts`: the newcomers of each of the last
//! twelve weeks, and the share of them active in each week that followed.
use chrono::{Datelike, NaiveDate};
use runique::{
    axum::{body::Body, http},
    prelude::*,
    utils::aliases::ADb,
};
use sea_orm::{Condition, ExprTrait, QueryTrait};
use sea_query::{
    Asterisk, Func, JoinType, PgDateTruncUnit, Query as Statement, extension::postgres::PgFunc,
};

use crate::{
    Asked,
    activity::counters::rows,
    enter_paid_analysis, kept_if, kept_or_read,
    reading::{
        periods::{key, moved, start_of_day, today},
        scope::Scope,
    },
    share,
};
use base_bot::relay::forward_to_bot;
use base_web::response::Failure;
use entities_measures::member_daily_stat as stat;
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};

const WEEKS: i64 = 12;
const KEPT_SECONDS: u64 = 1800;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCohorts {
    pub weeks: i64,
    pub channel_ignored: bool,
    pub cohorts: Vec<Cohort>,
}

/// The newcomers of a week, and the share of them active in it and in each
/// one since; `null` for those to come.
#[derive(Serialize)]
pub struct Cohort {
    pub week: String,
    pub size: i64,
    pub retention: Vec<Option<f64>>,
}

/// The newcomers of each week.
type Sizes = Vec<(NaiveDateTime, i64)>;
/// By week of arrival and by week since, how many of them were active.
type Active = Vec<(NaiveDateTime, NaiveDateTime, i64)>;

/// The Monday of the week of `day`.
fn monday_of(day: NaiveDate) -> NaiveDate {
    moved(day, -i64::from(day.weekday().num_days_from_monday()))
}

/// `GET /analytics/audience/cohorts`. Filtered by role, tag or tenure, it is
/// the bot's to answer.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let scope = Scope::asked(db, guild_id, &asked).await?;
    if scope.is_by_group {
        return Ok(forward_to_bot(request).await);
    }
    let cache_key = format!(
        "guild:{guild_id}:analytics:audience:cohorts:{}",
        scope.members_key()
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let first_week = moved(monday_of(today()), -7 * (WEEKS - 1));
        let (sizes, active) = read_rows(db, guild_id, &scope, first_week).await?;
        let sizes: HashMap<NaiveDate, i64> = sizes
            .into_iter()
            .map(|(week, size)| (week.date(), size))
            .collect();
        // For each cohort and each week since, how many were active.
        let active: HashMap<(NaiveDate, i64), i64> = active
            .into_iter()
            .map(|(cohort, week, members)| ((cohort.date(), (week - cohort).num_weeks()), members))
            .collect();

        let cohorts = (0..WEEKS)
            .map(|place| {
                let week = moved(first_week, 7 * place);
                let size = sizes.get(&week).copied().unwrap_or(0);
                // The latest cohorts have fewer weeks behind them.
                let retention = (0..WEEKS)
                    .map(|later| {
                        if later >= WEEKS - place {
                            return None;
                        }
                        let stayed = active.get(&(week, later)).copied().unwrap_or(0);
                        share(stayed, size)
                    })
                    .collect();
                Cohort {
                    week: key(week),
                    size,
                    retention,
                }
            })
            .collect();
        kept_if(
            &ShownCohorts {
                weeks: WEEKS,
                channel_ignored: scope.is_by_channel(),
                cohorts,
            },
            scope.is_certain,
        )
    })
    .await
}

async fn read_rows(
    db: &ADb,
    guild_id: &str,
    scope: &Scope,
    first_week: NaiveDate,
) -> Result<(Sizes, Active), DbErr> {
    let data_id = data_server(db, guild_id).await;
    let newcomers = profile::Entity::find()
        .select_only()
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::IsBot.eq(false))
        .filter(profile::Column::GuildJoinedAt.gte(start_of_day(first_week)))
        .filter(scope.of_members(Expr::col((profile::Entity, profile::Column::UserId))));
    let week_of = |instant: Expr| PgFunc::date_trunc(PgDateTruncUnit::Week, instant);
    let sizes = newcomers
        .clone()
        .expr_as(week_of(Expr::col(profile::Column::GuildJoinedAt)), "cohort")
        .expr_as(Func::count(Expr::col(Asterisk)), "newcomers")
        .group_by(Expr::col("cohort"))
        .into_tuple()
        .all(db);
    // The database counts who came back each week: a busy server has a row
    // for each member and each day.
    let newcomers = newcomers
        .columns([profile::Column::UserId, profile::Column::GuildJoinedAt])
        .into_query();
    let of_newcomer = |column: profile::Column| Expr::col(("newcomer", column));
    let of_day = |column: stat::Column| Expr::col(("active_day", column));
    let day = Func::cust("to_date").args([of_day(stat::Column::DateKey), Expr::val("YYYY-MM-DD")]);
    let active = Statement::select()
        .expr_as(
            week_of(of_newcomer(profile::Column::GuildJoinedAt)),
            "cohort",
        )
        .expr_as(week_of(Expr::expr(day).cast_as("timestamp")), "active_week")
        .expr_as(
            Func::count_distinct(of_newcomer(profile::Column::UserId)),
            "members",
        )
        .from_subquery(newcomers, "newcomer")
        .join_as(
            JoinType::InnerJoin,
            stat::Entity,
            "active_day",
            Condition::all()
                .add(of_day(stat::Column::GuildId).eq(guild_id))
                .add(of_day(stat::Column::UserId).equals(("newcomer", profile::Column::UserId)))
                .add(of_day(stat::Column::DateKey).gte(key(first_week)))
                .add(
                    Condition::any()
                        .add(of_day(stat::Column::MessagesCount).gt(0))
                        .add(of_day(stat::Column::VoiceMinutes).gt(0)),
                ),
        )
        .group_by_col("cohort")
        .group_by_col("active_week")
        .to_owned();
    tokio::try_join!(sizes, rows(db, &active))
}
