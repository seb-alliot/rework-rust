//! The curve of the reviews.
use std::collections::BTreeMap;

use runique::prelude::{Serialize, *};

use runique::sea_orm::{
    ExprTrait, QueryTrait,
    sea_query::{Expr, Func, SelectStatement},
};

use super::{MOST_COUNTED, mean, number, reader::enter, reviews::Asked};
use base_database::db::now;
use base_web::response::Failure;
use entities_support::ticket_satisfaction::{Column, Entity};
use guild_core::access::InGuild;

/// What was received in a day, or in several.
#[derive(Clone, Copy, Default)]
struct Received {
    count: i64,
    sum: i64,
    comments: i64,
}

#[derive(Serialize)]
struct Summary {
    count: i64,
    average: Option<f64>,
    comments: i64,
}

impl From<Received> for Summary {
    fn from(received: Received) -> Self {
        Self {
            count: received.count,
            average: mean(received.sum, received.count),
            comments: received.comments,
        }
    }
}

#[derive(Serialize)]
struct ShownDay {
    date: NaiveDate,
    #[serde(flatten)]
    received: Summary,
}

#[derive(Serialize)]
struct Summaries {
    current: Summary,
    previous: Summary,
}

#[derive(Serialize)]
struct TrendAnswer {
    days: u64,
    current: Vec<ShownDay>,
    previous: Vec<ShownDay>,
    summary: Summaries,
}

/// The days from `start`, one after the other, then all together.
fn curve(
    days: &BTreeMap<NaiveDate, Received>,
    start: NaiveDate,
    length: usize,
) -> (Vec<ShownDay>, Summary) {
    let mut all = Received::default();
    let each = start
        .iter_days()
        .take(length)
        .map(|day| {
            let received = days.get(&day).copied().unwrap_or_default();
            all.count += received.count;
            all.sum += received.sum;
            all.comments += received.comments;
            ShownDay {
                date: day,
                received: received.into(),
            }
        })
        .collect();
    (each, all.into())
}

/// `GET /satisfaction/trend?days=`: the ratings by UTC day, beside those of as
/// many days before.
pub async fn read_trend(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    const USUAL_DAYS: f64 = 30.0;

    let db = &engine.db;
    let reader = enter(db, &member).await?;
    let days = number(&asked.days).map(f64::trunc);
    let days = days.filter(|days| *days != 0.0).unwrap_or(USUAL_DAYS);
    let days = days.clamp(7.0, 365.0) as u64;
    let back = |days: u64| {
        let today = now().date();
        today
            .checked_sub_days(runique::chrono::Days::new(days))
            .unwrap_or(today)
    };
    let (start, start_before) = (back(days - 1), back(2 * days - 1));

    // The day is worked out on the ratings kept, then the database counts by day.
    let ratings = Entity::find()
        .select_only()
        .column(Column::Rating)
        .column(Column::Comment)
        .column_as(Expr::col(Column::CreatedAt).cast_as("date"), "day")
        .filter(Column::GuildId.eq(reader.data_id.as_str()))
        .filter(Column::CreatedAt.gte(start_before.and_time(runique::chrono::NaiveTime::MIN)))
        .limit(MOST_COUNTED)
        .into_query();
    let each_day = SelectStatement::new()
        .expr(Expr::col("day"))
        .expr(Func::count(Expr::col("rating")))
        .expr(Func::sum(Expr::col("rating")))
        .expr(Func::count(Expr::col("comment")))
        .from_subquery(ratings, "rated")
        .group_by_col("day")
        .to_owned();
    let mut by_day: BTreeMap<NaiveDate, Received> = BTreeMap::new();
    for row in db.query_all(&each_day).await? {
        let (day, count, sum, comments) = row.try_get_many_by_index()?;
        let received = Received {
            count,
            sum,
            comments,
        };
        by_day.insert(day, received);
    }
    let length = days as usize;
    let (current, summary) = curve(&by_day, start, length);
    let (previous, summary_before) = curve(&by_day, start_before, length);
    Ok(Json(TrendAnswer {
        days,
        current,
        previous,
        summary: Summaries {
            current: summary,
            previous: summary_before,
        },
    })
    .into_response())
}
