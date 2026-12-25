//! `GET /analytics/growth-retention`: day by day, the members who came minus
//! those who left, and the share of the server that was active.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    Asked, enter_paid_analysis,
    reading::periods::{day_of_instant, key, leading_whole_number, moved, text_asked, today},
    rounded,
};
use base::common::web::response::Failure;
use entities_measures::guild_daily_stat::{Column, Entity};
use guild_core::access::InGuild;

const USUAL_DAYS: i64 = 90;

/// The share of `of` that `part` is, in whole percent.
fn percent(part: i32, of: i32) -> f64 {
    rounded(f64::from(part) / f64::from(of) * 100.0)
}

/// `GET /analytics/growth-retention?days=` or `?startDate=&endDate=`: 7 to
/// 365 days back from `endDate`, today by default.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let days = asked
        .get("days")
        .and_then(|sent| leading_whole_number(sent))
        .unwrap_or(USUAL_DAYS)
        .clamp(7, 365);
    // The dates are compared as they are sent, as the bot does: a day and an
    // hour still names its day.
    let end = text_asked(&asked, "endDate").map_or_else(|| key(today()), str::to_string);
    let start = text_asked(&asked, "startDate").map_or_else(
        || {
            let last = day_of_instant(&end).unwrap_or_else(today);
            key(moved(last, -days))
        },
        str::to_string,
    );

    let stats = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::DateKey.gte(start))
        .filter(Column::DateKey.lte(end))
        .order_by_asc(Column::DateKey)
        .all(db)
        .await?;

    let mut grown = 0_i64;
    let trend: Vec<Value> = stats
        .iter()
        .map(|day| {
            let net = i64::from(day.members_joined) - i64::from(day.members_left);
            grown += net;
            let retention = if day.total_members > 0 {
                percent(day.active_members, day.total_members)
            } else {
                0.0
            };
            json!({
                "dateKey": day.date_key,
                "netGrowth": net,
                "cumulativeGrowth": grown,
                "activeMembers": day.active_members,
                "totalMembers": day.total_members,
                "retentionRate": retention as i64,
            })
        })
        .collect();

    let joins: i64 = stats.iter().map(|day| i64::from(day.members_joined)).sum();
    let leaves: i64 = stats.iter().map(|day| i64::from(day.members_left)).sum();
    let active: i64 = stats.iter().map(|day| i64::from(day.active_members)).sum();
    let average_active = rounded(active as f64 / stats.len().max(1) as f64);
    let retention = stats.last().map_or(0.0, |day| {
        percent(day.active_members, day.total_members.max(1))
    });
    Ok(Json(json!({
        "growthTrend": trend,
        "metrics": {
            "totalJoins": joins,
            "totalLeaves": leaves,
            "netGrowth": joins - leaves,
            "avgActiveMembers": average_active as i64,
            "currentRetention": retention as i64,
        },
    }))
    .into_response())
}
