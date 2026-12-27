//! `GET /analytics/growth-retention`: day by day, the members who came minus
//! those who left, and the share of the server that was active.
use runique::prelude::*;
use sea_orm::DerivePartialModel;

use crate::{
    Asked, enter_paid_analysis,
    reading::periods::{day_of_instant, key, leading_whole_number, moved, text_asked, today},
    rounded,
};
use base_web::response::Failure;
use entities_measures::guild_daily_stat::{Column, Entity};
use guild_core::access::InGuild;

const USUAL_DAYS: i64 = 90;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Day {
    date_key: String,
    total_members: i32,
    active_members: i32,
    members_joined: i32,
    members_left: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGrowth {
    pub growth_trend: Vec<GrowthOfDay>,
    pub metrics: GrowthTotals,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowthOfDay {
    pub date_key: String,
    pub net_growth: i64,
    pub cumulative_growth: i64,
    pub active_members: i32,
    pub total_members: i32,
    pub retention_rate: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrowthTotals {
    pub total_joins: i64,
    pub total_leaves: i64,
    pub net_growth: i64,
    pub avg_active_members: i64,
    pub current_retention: i64,
}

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

    let stats: Vec<Day> = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::DateKey.gte(start))
        .filter(Column::DateKey.lte(end))
        .order_by_asc(Column::DateKey)
        .into_partial_model()
        .all(db)
        .await?;

    let joins: i64 = stats.iter().map(|day| i64::from(day.members_joined)).sum();
    let leaves: i64 = stats.iter().map(|day| i64::from(day.members_left)).sum();
    let active: i64 = stats.iter().map(|day| i64::from(day.active_members)).sum();
    let average_active = rounded(active as f64 / stats.len().max(1) as f64);
    let retention = stats.last().map_or(0.0, |day| {
        percent(day.active_members, day.total_members.max(1))
    });

    let mut grown = 0_i64;
    let trend = stats
        .into_iter()
        .map(|day| {
            let net = i64::from(day.members_joined) - i64::from(day.members_left);
            grown += net;
            let retention = if day.total_members > 0 {
                percent(day.active_members, day.total_members)
            } else {
                0.0
            };
            GrowthOfDay {
                date_key: day.date_key,
                net_growth: net,
                cumulative_growth: grown,
                active_members: day.active_members,
                total_members: day.total_members,
                retention_rate: retention as i64,
            }
        })
        .collect();
    Ok(Json(ShownGrowth {
        growth_trend: trend,
        metrics: GrowthTotals {
            total_joins: joins,
            total_leaves: leaves,
            net_growth: joins - leaves,
            avg_active_members: average_active as i64,
            current_retention: retention as i64,
        },
    })
    .into_response())
}
