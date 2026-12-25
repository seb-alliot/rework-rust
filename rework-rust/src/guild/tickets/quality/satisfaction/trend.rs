//! The curve of the reviews.
use std::collections::BTreeMap;

use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{MOST_COUNTED, mean, number, reader::enter, reviews::Asked};
use base::common::{database::db::now, web::response::Failure};
use entities_support::ticket_satisfaction::{Column, Entity};
use guild_core::access::InGuild;

/// What was received in a day, or in several.
#[derive(Clone, Copy, Default)]
struct Received {
    count: i64,
    sum: i64,
    comments: i64,
}

/// The days from `start`, one after the other, then all together.
fn curve(
    days: &BTreeMap<NaiveDate, Received>,
    start: NaiveDate,
    length: usize,
) -> (Vec<Value>, Value) {
    let mut all = Received::default();
    let each = start
        .iter_days()
        .take(length)
        .map(|day| {
            let received = days.get(&day).copied().unwrap_or_default();
            all.count += received.count;
            all.sum += received.sum;
            all.comments += received.comments;
            json!({
                "date": day.format("%Y-%m-%d").to_string(),
                "count": received.count,
                "average": mean(received.sum, received.count),
                "comments": received.comments,
            })
        })
        .collect();
    let summary = json!({
        "count": all.count,
        "average": mean(all.sum, all.count),
        "comments": all.comments,
    });
    (each, summary)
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
            .checked_sub_days(chrono::Days::new(days))
            .unwrap_or(today)
    };
    let (start, start_before) = (back(days - 1), back(2 * days - 1));

    let ratings: Vec<(i32, NaiveDateTime, bool)> = Entity::find()
        .select_only()
        .columns([Column::Rating, Column::CreatedAt])
        .column_as(Column::Comment.is_not_null(), "has_comment")
        .filter(Column::GuildId.eq(reader.data_id.as_str()))
        .filter(Column::CreatedAt.gte(start_before.and_time(chrono::NaiveTime::MIN)))
        .limit(MOST_COUNTED)
        .into_tuple()
        .all(db)
        .await?;
    let mut by_day: BTreeMap<NaiveDate, Received> = BTreeMap::new();
    for (rating, at, has_comment) in ratings {
        let received = by_day.entry(at.date()).or_default();
        received.count += 1;
        received.sum += i64::from(rating);
        received.comments += i64::from(has_comment);
    }
    let length = days as usize;
    let (current, summary) = curve(&by_day, start, length);
    let (previous, summary_before) = curve(&by_day, start_before, length);
    Ok(Json(json!({
        "days": days,
        "current": current,
        "previous": previous,
        "summary": { "current": summary, "previous": summary_before },
    }))
    .into_response())
}
