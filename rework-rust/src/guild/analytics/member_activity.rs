//! `GET /analytics/members?userId=` and `GET /analytics/correlation`: the
//! messages and the voice minutes of the members, day by day for one of them,
//! and summed for each one to set the two against each other.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{
    Asked, enter_paid_analysis, enter_to_read,
    periods::{days_asked, key, moved, text_asked, today},
};
use crate::{
    common::response::Failure,
    entities::member_daily_stat::{Column, Entity},
    guild::access::InGuild,
};

const USUAL_PERIOD: i64 = 30;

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
    let days = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::UserId.eq(user_id))
        .filter(Column::DateKey.gte(key(moved(today(), -period))))
        .order_by_asc(Column::DateKey)
        .all(db)
        .await?;

    let total_messages: i64 = days.iter().map(|day| i64::from(day.messages_count)).sum();
    let total_voice: i64 = days.iter().map(|day| i64::from(day.voice_minutes)).sum();
    let trend: Vec<Value> = days
        .iter()
        .map(|day| {
            json!({
                "dateKey": day.date_key,
                "messages": day.messages_count,
                "voiceMinutes": day.voice_minutes,
            })
        })
        .collect();
    Ok(Json(json!({
        "userId": user_id,
        "period": period,
        "totalMessages": total_messages,
        "totalVoiceMinutes": total_voice,
        "activeDays": days.len(),
        "dailyTrend": trend,
    }))
    .into_response())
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

    let points: Vec<Value> = members
        .iter()
        .map(|(user_id, messages, voice)| (user_id, messages.unwrap_or(0), voice.unwrap_or(0)))
        .filter(|(_, messages, voice)| *messages > 0 || *voice > 0)
        .map(|(user_id, messages, voice)| {
            json!({ "userId": user_id, "messages": messages, "voice": voice })
        })
        .collect();
    Ok(Json(json!({ "data": points })).into_response())
}
