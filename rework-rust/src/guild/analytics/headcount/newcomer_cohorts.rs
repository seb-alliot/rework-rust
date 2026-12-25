//! `GET /analytics/audience/cohorts`: the newcomers of each of the last
//! twelve weeks, and the share of them active in each week that followed.
use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Body, http},
    prelude::*,
};
use sea_orm::{Condition, QueryTrait};

use crate::{
    Asked, enter_paid_analysis, kept_if, kept_or_read,
    reading::{
        periods::{day_of_key, key, moved, start_of_day, today},
        scope::Scope,
    },
    share,
};
use base::{bot::relay::forward_to_bot, common::web::response::Failure};
use entities_measures::member_daily_stat as stat;
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};

const WEEKS: i64 = 12;
const KEPT_SECONDS: u64 = 1800;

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
        let data_id = data_server(db, guild_id).await;
        let newcomers = profile::Entity::find()
            .select_only()
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(profile::Column::IsBot.eq(false))
            .filter(profile::Column::GuildJoinedAt.gte(start_of_day(first_week)))
            .filter(scope.of_members(Expr::col((profile::Entity, profile::Column::UserId))));
        // The database picks the newcomers' days itself: a busy server has
        // more newcomers than a query takes parameters.
        let active_days = stat::Entity::find()
            .select_only()
            .columns([stat::Column::UserId, stat::Column::DateKey])
            .filter(stat::Column::GuildId.eq(guild_id))
            .filter(stat::Column::DateKey.gte(key(first_week)))
            .filter(
                Condition::any()
                    .add(stat::Column::MessagesCount.gt(0))
                    .add(stat::Column::VoiceMinutes.gt(0)),
            )
            .filter(
                stat::Column::UserId.in_subquery(
                    newcomers
                        .clone()
                        .column(profile::Column::UserId)
                        .into_query(),
                ),
            )
            .into_tuple::<(String, String)>()
            .all(db);
        let joined = newcomers
            .columns([profile::Column::UserId, profile::Column::GuildJoinedAt])
            .into_tuple::<(String, NaiveDateTime)>()
            .all(db);
        let (joined, active_days) = tokio::try_join!(joined, active_days)?;

        let mut sizes: HashMap<NaiveDate, i64> = HashMap::new();
        let mut week_of: HashMap<&str, NaiveDate> = HashMap::new();
        for (user_id, joined_at) in &joined {
            let week = monday_of(joined_at.date());
            *sizes.entry(week).or_default() += 1;
            week_of.insert(user_id, week);
        }
        // For each cohort and each week since, who was active.
        let mut active: HashMap<(NaiveDate, i64), HashSet<&str>> = HashMap::new();
        for (user_id, day) in &active_days {
            let (Some(cohort), Some(day)) = (week_of.get(user_id.as_str()), day_of_key(day)) else {
                continue;
            };
            let later = (monday_of(day) - *cohort).num_weeks();
            if later >= 0 {
                active.entry((*cohort, later)).or_default().insert(user_id);
            }
        }

        let cohorts: Vec<Value> = (0..WEEKS)
            .map(|place| {
                let week = moved(first_week, 7 * place);
                let size = sizes.get(&week).copied().unwrap_or(0);
                // The latest cohorts have fewer weeks behind them.
                let retention: Vec<Option<f64>> = (0..WEEKS)
                    .map(|later| {
                        if later >= WEEKS - place {
                            return None;
                        }
                        let stayed = active.get(&(week, later)).map_or(0, HashSet::len);
                        share(i64::try_from(stayed).unwrap_or(0), size)
                    })
                    .collect();
                json!({ "week": key(week), "size": size, "retention": retention })
            })
            .collect();
        kept_if(
            &json!({
                "weeks": WEEKS,
                "channelIgnored": scope.is_by_channel(),
                "cohorts": cohorts,
            }),
            scope.is_certain,
        )
    })
    .await
}
