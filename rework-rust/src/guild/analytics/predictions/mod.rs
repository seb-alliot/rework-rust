//! `GET /api/dashboard/guilds/{guild_id}/predictions?days=30`: where the
//! members, the messages and the voice are heading, the days that stand out,
//! and when the server is alive. From full days only: the one under way would
//! drag every trend down.
mod habits;
mod series;
mod trend_lines;

use chrono::{Datelike, NaiveDate, NaiveTime};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use self::{
    habits::{Habits, habits},
    series::{Alert, Point, Projection},
    trend_lines::{Fit, Observation},
};
use super::{ANALYTICS, Asked, Found, is_on_free_plan, kept_or_read, rounded, to_keep};
use crate::{
    activity::activity_heatmap::{reading_zone, slot_of},
    reading::periods::{day_of_key, days_asked, key, moved, today},
};
use base_web::response::Failure;
use entities_measures::{guild_daily_stat as daily, guild_hourly_stat as hourly};
use guild_core::{access::InGuild, features::sections::Sections};

const KEPT_SECONDS: u64 = 120;
/// Below, a line would only be noise.
const FEWEST_DAYS: usize = 5;
/// Below, the profile of the week is told unsure.
const SURE_DAYS: usize = 14;

const DAYS: [&str; 7] = [
    "Dimanche", "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi",
];

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, ANALYTICS).await?;
    if is_on_free_plan(db, guild_id).await? {
        let why = json!({
            "error": "plan_required",
            "message": t("api.predictions_paid_plan_only"),
        });
        return Err(Failure::Refused(StatusCode::PAYMENT_REQUIRED, why));
    }
    let days = days_asked(&asked, "days", 30, 7, 90);
    let cache_key = format!("guild:{guild_id}:predictions:{days}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        predicted(db, guild_id, days).await
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Predictions<'a> {
    members_trend: &'a [Point],
    messages_trend: &'a [Point],
    voice_trend: &'a [Point],
    growth_forecast: Value,
    anomalies: Vec<Alert>,
    seasonality: Habits,
    observed_days: usize,
    has_data: bool,
}

/// A full day of the server.
struct Day {
    date: NaiveDate,
    members: i32,
    messages: i32,
    voice_minutes: i32,
    left: i32,
}

async fn predicted(db: &ADb, guild_id: &str, days: i64) -> Result<Found, Failure> {
    let today = today();
    let (start, today) = (key(moved(today, -days)), key(today));
    let (days, hours, zone) = tokio::try_join!(
        full_days(db, guild_id, &start, &today),
        messages_by_hour(db, guild_id, &start, &today),
        reading_zone(db, guild_id, None),
    )?;
    let Some(first) = days.first() else {
        return to_keep(&nothing_yet());
    };

    let observed = |value: fn(&Day) -> i32| -> Vec<Observation> {
        days.iter()
            .map(|day| Observation {
                x: (day.date - first.date).num_days() as f64,
                y: f64::from(value(day)),
                date: day.date,
            })
            .collect()
    };
    let members = observed(|day| day.members);
    let of_members = Projection::of_level(&members);
    let of_messages = Projection::of_flow(&observed(|day| day.messages));
    let of_voice = Projection::of_flow(&observed(|day| day.voice_minutes));
    let of_departures = Projection::of_flow(&observed(|day| day.left));

    let mut anomalies: Vec<Alert> = of_messages.alerts("messages", "messages");
    anomalies.extend(of_voice.alerts("voice", "activité vocale"));
    anomalies.extend(of_departures.alerts("leaves", "départs"));
    anomalies.sort_by(|one, other| other.deviation.total_cmp(&one.deviation));

    let mut by_hour = [0_i64; 24];
    for (day, hour, messages) in hours {
        let instant = day_of_key(&day)
            .zip(u32::try_from(hour).ok())
            .and_then(|(day, hour)| Some(day.and_time(NaiveTime::from_hms_opt(hour, 0, 0)?)));
        if let Some(instant) = instant {
            by_hour[slot_of(instant, zone).2] += messages.unwrap_or(0);
        }
    }
    to_keep(&Predictions {
        members_trend: &of_members.points,
        messages_trend: &of_messages.points,
        voice_trend: &of_voice.points,
        growth_forecast: growth(&of_members.fit, &members),
        anomalies,
        seasonality: habits(&days, &by_hour),
        observed_days: days.len(),
        has_data: days.len() >= FEWEST_DAYS,
    })
}

async fn full_days(db: &ADb, guild_id: &str, start: &str, today: &str) -> Result<Vec<Day>, DbErr> {
    use daily::{Column, Entity};
    let days: Vec<(String, i32, i32, i32, i32)> = Entity::find()
        .select_only()
        .columns([
            Column::DateKey,
            Column::TotalMembers,
            Column::MessagesCount,
            Column::VoiceMinutes,
            Column::MembersLeft,
        ])
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(start))
        .filter(Column::DateKey.lt(today))
        .order_by_asc(Column::DateKey)
        .into_tuple()
        .all(db)
        .await?;
    Ok(days
        .into_iter()
        .filter_map(|(date, members, messages, voice_minutes, left)| {
            Some(Day {
                date: day_of_key(&date)?,
                members,
                messages,
                voice_minutes,
                left,
            })
        })
        .collect())
}

/// The messages of each hour of each day, in UTC: an hour isn't at the same
/// place of the server's clock on both sides of a change of time.
async fn messages_by_hour(
    db: &ADb,
    guild_id: &str,
    start: &str,
    today: &str,
) -> Result<Vec<(String, i32, Option<i64>)>, DbErr> {
    use hourly::{Column, Entity};
    Entity::find()
        .select_only()
        .columns([Column::DateKey, Column::Hour])
        .column_as(Column::MessagesCount.sum(), "messages")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::DateKey.gte(start))
        .filter(Column::DateKey.lt(today))
        .group_by(Column::DateKey)
        .group_by(Column::Hour)
        .into_tuple()
        .all(db)
        .await
}

/// Where the number of members is heading. In JSON: too few days give whole
/// zeros where a line gives decimals.
fn growth(fit: &Fit, members: &[Observation]) -> Value {
    let last = members.last().map_or((0.0, 0.0), |last| (last.x, last.y));
    if members.len() < FEWEST_DAYS {
        return json!({
            "predicted7d": last.1,
            "predicted30d": last.1,
            "confidence": 0,
            "dailyNet": 0,
        });
    }
    // From the line, not from the last day: an odd day shifts nothing.
    let in_days = |days: f64| rounded(fit.at(last.0) + fit.slope * days).max(0.0);
    let sample = (members.len() as f64 / SURE_DAYS as f64).min(1.0);
    json!({
        "predicted7d": in_days(7.0),
        "predicted30d": in_days(30.0),
        "confidence": rounded((fit.r_squared * sample * 100.0).clamp(5.0, 95.0)),
        "dailyNet": rounded(fit.slope * 100.0) / 100.0,
    })
}

/// From Sunday, 0.
fn weekday_of(day: NaiveDate) -> usize {
    day.weekday().num_days_from_sunday() as usize
}

fn nothing_yet() -> Value {
    json!({
        "membersTrend": [],
        "messagesTrend": [],
        "voiceTrend": [],
        "growthForecast": {
            "predicted7d": 0,
            "predicted30d": 0,
            "confidence": 0,
            "dailyNet": 0,
        },
        "anomalies": [],
        "seasonality": {
            "busiestDay": DAYS[0],
            "quietestDay": DAYS[0],
            "busiestHour": 0,
            "quietestHour": 0,
            "weekdayAverages": vec![0; 7],
            "hourlyAverages": vec![0; 24],
            "lowConfidence": true,
        },
        "observedDays": 0,
        "hasData": false,
    })
}
