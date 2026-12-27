//! `GET /analytics/members?userId=` and `GET /analytics/correlation`: the
//! messages and the voice minutes of the members, day by day for one of them,
//! and summed for each one to set the two against each other.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::t};
use sea_orm::DerivePartialModel;

use crate::{
    Asked, enter_paid_analysis, enter_to_read,
    reading::periods::{days_asked, key, moved, text_asked, today},
};
use base_web::response::Failure;
use entities_measures::member_daily_stat::{Column, Entity};
use guild_core::access::InGuild;

const USUAL_PERIOD: i64 = 30;

/// What the member did on a day.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Day {
    date_key: String,
    messages_count: i32,
    voice_minutes: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberActivityAnswer<'a> {
    pub user_id: &'a str,
    pub period: i64,
    pub total_messages: i64,
    pub total_voice_minutes: i64,
    pub active_days: usize,
    pub daily_trend: Vec<ListedTrend<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedTrend<'a> {
    pub date_key: &'a str,
    pub messages: i32,
    pub voice_minutes: i32,
}

/// `GET /analytics/members?userId=&period=`: one member over the last 7 to
/// 90 days, the oldest day first.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let Some(user_id) = text_asked(&asked, "userId") else {
        let why = t("api.analytics_user_required");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let period = days_asked(&asked, "period", USUAL_PERIOD, 7, 90);

    // The counters stay with their own server, even inside a network.
    let days: Vec<Day> = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::UserId.eq(user_id))
        .filter(Column::DateKey.gte(key(moved(today(), -period))))
        .order_by_asc(Column::DateKey)
        .into_partial_model()
        .all(db)
        .await?;

    let total_messages: i64 = days.iter().map(|day| i64::from(day.messages_count)).sum();
    let total_voice: i64 = days.iter().map(|day| i64::from(day.voice_minutes)).sum();
    let trend: Vec<_> = days
        .iter()
        .map(|day| ListedTrend {
            date_key: &day.date_key,
            messages: day.messages_count,
            voice_minutes: day.voice_minutes,
        })
        .collect();
    Ok(Json(MemberActivityAnswer {
        user_id,
        period,
        total_messages,
        total_voice_minutes: total_voice,
        active_days: days.len(),
        daily_trend: trend,
    })
    .into_response())
}

#[derive(Serialize)]
pub struct DataAnswer<'a> {
    pub data: Vec<ListedPoint<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedPoint<'a> {
    pub user_id: &'a str,
    pub messages: i64,
    pub voice: i64,
}

/// `GET /analytics/correlation?period=`: for each member who wrote or spoke
/// over the last 1 to 365 days, how much of each.
pub async fn read_all(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let period = days_asked(&asked, "period", USUAL_PERIOD, 1, 365);

    let members: Vec<(String, Option<i64>, Option<i64>)> = Entity::find()
        .select_only()
        .column(Column::UserId)
        .column_as(Column::MessagesCount.sum(), "messages")
        .column_as(Column::VoiceMinutes.sum(), "voice")
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::DateKey.gte(key(moved(today(), -period))))
        .group_by(Column::UserId)
        .into_tuple()
        .all(db)
        .await?;

    let points: Vec<_> = members
        .iter()
        .map(|(user_id, messages, voice)| (user_id, messages.unwrap_or(0), voice.unwrap_or(0)))
        .filter(|(_, messages, voice)| *messages > 0 || *voice > 0)
        .map(|(user_id, messages, voice)| ListedPoint {
            user_id,
            messages,
            voice,
        })
        .collect();
    Ok(Json(DataAnswer { data: points }).into_response())
}
