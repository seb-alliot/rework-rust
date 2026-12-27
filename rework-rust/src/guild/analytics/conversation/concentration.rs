//! `GET /analytics/conversation/concentration`: whether a few members do
//! everything, with the share of the most active, the Gini index and the
//! Lorenz curve.
use runique::{
    axum::{body::Body, http},
    prelude::{serde_json::json, *},
};
use sea_query::{Asterisk, Func, Order, Query as Statement, SelectStatement};

use crate::{
    Asked,
    activity::counters::{By, Counter, Metric, rows},
    enter_paid_analysis, kept_if, kept_or_read,
    reading::{periods::Range, scope::Scope},
    rounded, share,
};
use base_bot::relay::forward_to_bot;
use base_web::response::Failure;
use guild_core::access::InGuild;

const KEPT_SECONDS: u64 = 600;
/// The points of the Lorenz curve, one every 5 % of the members.
const POINTS: usize = 20;

#[derive(Serialize)]
pub struct ShownConcentration<'a> {
    pub available: bool,
    pub metric: &'a str,
    pub current: Spread,
    pub previous: Spread,
}

/// How what the members did is spread among them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spread {
    pub members: usize,
    pub total: i64,
    #[serde(rename = "top1Share")]
    pub top1_share: f64,
    #[serde(rename = "top10Share")]
    pub top10_share: f64,
    #[serde(rename = "top10MembersShare")]
    pub top10_members_share: f64,
    pub members_for_half: usize,
    pub gini: f64,
    pub lorenz: Vec<LorenzPoint>,
}

/// The share of the activity the least active `members` percent make.
#[derive(Serialize)]
pub struct LorenzPoint {
    pub members: usize,
    pub activity: f64,
}

/// `GET /analytics/conversation/concentration?metric=`. Filtered by role, tag
/// or tenure, it is the bot's to answer.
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
    let metric = Metric::asked(&asked);
    let cache_key = format!(
        "guild:{guild_id}:analytics:conversation:concentration:{}:{}",
        scope.cache_key(&range),
        metric.name()
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let Some(counter) = Counter::of_members(metric, &scope) else {
            return kept_if(
                &json!({ "available": false, "metric": metric.name() }),
                scope.is_certain,
            );
        };
        let (now, before) = (
            as_active(counter.sums(guild_id, &scope, &range.keys(), &[By::Member])),
            as_active(counter.sums(guild_id, &scope, &range.previous_keys(), &[By::Member])),
        );
        let (now, before) = tokio::try_join!(
            rows::<(i64, i64)>(db, &now),
            rows::<(i64, i64)>(db, &before),
        )?;
        kept_if(
            &ShownConcentration {
                available: true,
                metric: metric.name(),
                current: spread(now),
                previous: spread(before),
            },
            scope.is_certain,
        )
    })
    .await
}

/// How many members add up to each value of `sums`, from the lowest, without
/// those who did nothing: who they are isn't asked.
fn as_active(sums: SelectStatement) -> SelectStatement {
    // Here only: elsewhere its `max` would hide that of the numbers.
    use sea_query::ExprTrait;

    Statement::select()
        .expr(Expr::col("total"))
        .expr_as(Func::count(Expr::col(Asterisk)), "members")
        .from_subquery(sums, "summed")
        .and_where(Expr::col("total").gt(0))
        .group_by_col("total")
        .order_by("total", Order::Asc)
        .to_owned()
}

/// How what the members did is spread among them: each value, from the
/// lowest, and how many members reach it.
fn spread(sums: Vec<(i64, i64)>) -> Spread {
    let values: Vec<i64> = sums
        .into_iter()
        .flat_map(|(value, members)| {
            std::iter::repeat_n(value, usize::try_from(members).unwrap_or(0))
        })
        .collect();
    let count = values.len();
    let total: i64 = values.iter().sum();
    let of_first = |most: usize| -> f64 {
        let sum = values.iter().rev().take(most).sum();
        share(sum, total).unwrap_or(0.0)
    };
    // How many of the most active make half of it.
    let mut reached = 0;
    let for_half = values
        .iter()
        .rev()
        .position(|value| {
            reached += value;
            2 * reached >= total
        })
        .map_or(0, |place| place + 1);
    let lorenz = (0..=POINTS)
        .map(|point| {
            // Half up, as JavaScript rounds.
            let members = (2 * count * point + POINTS) / (2 * POINTS);
            let sum = values.iter().take(members).sum();
            LorenzPoint {
                members: point * 5,
                activity: share(sum, total).unwrap_or(0.0),
            }
        })
        .collect();
    Spread {
        members: count,
        total,
        top1_share: of_first(count.div_ceil(100).max(1)),
        top10_share: of_first(count.div_ceil(10).max(1)),
        top10_members_share: of_first(10),
        members_for_half: for_half,
        gini: gini(&values, total),
        lorenz,
    }
}

/// The Gini index of values from the lowest to the highest: 0 when everyone
/// does the same, 1 when one does everything.
fn gini(values: &[i64], total: i64) -> f64 {
    if values.len() < 2 || total == 0 {
        return 0.0;
    }
    let count = values.len() as f64;
    let weighted: f64 = values
        .iter()
        .enumerate()
        .map(|(place, value)| (place + 1) as f64 * *value as f64)
        .sum();
    let index = 2.0 * weighted / (count * total as f64) - (count + 1.0) / count;
    rounded(index * 1000.0) / 1000.0
}
