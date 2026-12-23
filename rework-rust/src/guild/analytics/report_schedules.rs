//! `/analytics/reports`: the statistics sent every week or every month, in a
//! channel or to members. The bot writes and sends them; here their schedule
//! is read and written. The free plan has none.
use chrono::{Datelike, NaiveDate, NaiveTime, Offset, TimeDelta, TimeZone};
use chrono_tz::Tz;
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{
    discord_id, discord_ids, enter, enter_to_configure, is_on_free_plan, paid_plan_only, rounded,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{format::iso_date, request::JsonBody, response::Failure, sent_values::number},
    entities::analytics_report_schedule::{ActiveModel, Column, Entity, Model},
    guild::{
        access::{InGuild, Own},
        members::member_profile::reading_zone,
    },
};

const MOST_PER_SERVER: u64 = 10;
const MOST_MEMBERS_TOLD: usize = 10;
/// The days looked ahead for the next sending: two months.
const DAYS_AHEAD: i64 = 62;

const SECTIONS: [&str; 7] = [
    "kotbo_work",
    "overview",
    "top_members",
    "top_channels",
    "anomalies",
    "moderation",
    "responses",
];
/// The sections of a report that names none.
const USUAL_SECTIONS: [&str; 5] = [
    "kotbo_work",
    "overview",
    "top_members",
    "top_channels",
    "anomalies",
];

#[derive(Deserialize)]
pub struct ScheduleInPath {
    id: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Frequency {
    Weekly,
    Monthly,
}

impl Frequency {
    fn name(self) -> &'static str {
        match self {
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }
}

/// A schedule as the page sent it, checked.
struct Schedule {
    frequency: Frequency,
    /// 0 is Sunday.
    weekday: i32,
    month_day: i32,
    /// In the server's time zone.
    hour: i32,
    channel_id: Option<String>,
    user_ids: Vec<String>,
    sections: Vec<String>,
    enabled: bool,
}

/// A whole number brought back between `lowest` and `highest`, `usual` when
/// none was sent.
fn whole(sent: Option<&Value>, lowest: i32, highest: i32, usual: i32) -> i32 {
    number(sent).map_or(usual, |number| {
        rounded(number).clamp(f64::from(lowest), f64::from(highest)) as i32
    })
}

/// The schedule in `body`, or the name of the first field that is wrong.
fn schedule_in(body: &Value) -> Result<Schedule, &'static str> {
    let frequency = match body.get("frequency").and_then(Value::as_str) {
        Some("weekly") => Frequency::Weekly,
        Some("monthly") => Frequency::Monthly,
        _ => return Err("frequency"),
    };
    let channel_id = discord_id(body.get("channelId"));
    let user_ids = discord_ids(body.get("userIds"), MOST_MEMBERS_TOLD);
    if channel_id.is_none() && user_ids.is_empty() {
        return Err("recipients");
    }
    let mut sections: Vec<String> = Vec::new();
    let sent_sections = body.get("sections").and_then(Value::as_array);
    for section in sent_sections.into_iter().flatten() {
        if let Some(section) = section.as_str()
            && SECTIONS.contains(&section)
            && !sections.iter().any(|kept| kept == section)
        {
            sections.push(section.to_string());
        }
    }
    if sections.is_empty() {
        sections = USUAL_SECTIONS.map(str::to_string).to_vec();
    }
    Ok(Schedule {
        frequency,
        weekday: whole(body.get("weekday"), 0, 6, 1),
        month_day: whole(body.get("monthDay"), 1, 28, 1),
        hour: whole(body.get("hour"), 0, 23, 9),
        channel_id,
        user_ids,
        sections,
        enabled: body.get("enabled") != Some(&Value::Bool(false)),
    })
}

/// The instant the clocks of `zone` show `hour` on `day`. The offset is read
/// again at the instant found: on the day the clocks change, the morning
/// hasn't the evening's.
pub(in crate::guild) fn instant_of(zone: Tz, day: NaiveDate, hour: i32) -> NaiveDateTime {
    let on_the_clock = day.and_time(NaiveTime::MIN) + TimeDelta::hours(i64::from(hour));
    let ahead = |at: NaiveDateTime| {
        let seconds = zone.offset_from_utc_datetime(&at).fix().local_minus_utc();
        TimeDelta::seconds(i64::from(seconds))
    };
    let guess = on_the_clock - ahead(on_the_clock);
    on_the_clock - ahead(guess)
}

/// The next sending after `now`, at the hour of the server's time zone.
fn next_sending(schedule: &Schedule, zone: Tz, now: NaiveDateTime) -> NaiveDateTime {
    let today = zone.from_utc_datetime(&now).date_naive();
    (0..=DAYS_AHEAD)
        .map(|days| today + TimeDelta::days(days))
        .filter(|day| match schedule.frequency {
            Frequency::Monthly => day.day() as i32 == schedule.month_day,
            Frequency::Weekly => day.weekday().num_days_from_sunday() as i32 == schedule.weekday,
        })
        .map(|day| instant_of(zone, day, schedule.hour))
        .find(|instant| *instant > now)
        // Checked settings always find a day: a week later, as the bot does.
        .unwrap_or(now + TimeDelta::days(7))
}

fn wrong_field(field: &str) -> Failure {
    Failure::Refused(
        StatusCode::BAD_REQUEST,
        json!({ "error": t("api.analytics_report_invalid"), "field": field }),
    )
}

fn not_found() -> Failure {
    let why = t("api.analytics_report_not_found");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

fn shown(schedule: &Model) -> Value {
    json!({
        "id": schedule.id,
        "guildId": schedule.guild_id,
        "frequency": schedule.frequency,
        "weekday": schedule.weekday,
        "monthDay": schedule.month_day,
        "hour": schedule.hour,
        "channelId": schedule.channel_id,
        "userIds": schedule.user_ids.as_deref().unwrap_or_default(),
        "sections": schedule.sections.as_deref().unwrap_or_default(),
        "enabled": schedule.enabled,
        "nextRunAt": iso_date(&schedule.next_run_at),
        "lastSentAt": schedule.last_sent_at.as_ref().map(iso_date),
        "createdById": schedule.created_by_id,
        "createdAt": iso_date(&schedule.created_at),
        "updatedAt": iso_date(&schedule.updated_at),
    })
}

/// `GET /analytics/reports`: the schedules, the oldest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if is_on_free_plan(db, &member.guild_id).await? {
        return Err(paid_plan_only());
    }
    let schedules = Entity::find()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_asc(Column::CreatedAt)
        .all(db)
        .await?;
    let schedules: Vec<Value> = schedules.iter().map(shown).collect();
    Ok(Json(json!({ "schedules": schedules })).into_response())
}

/// `POST /analytics/reports`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let sent = schedule_in(&body).map_err(wrong_field)?;

    let guild_id = member.guild_id.as_str();
    let zone = reading_zone(db, guild_id, "").await?;
    let next_run_at = next_sending(&sent, zone, Utc::now().naive_utc());
    let kept = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .count(db)
        .await?;
    if kept >= MOST_PER_SERVER {
        let why = tf("api.analytics_report_limit", &[MOST_PER_SERVER]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    let schedule = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        frequency: Set(sent.frequency.name().to_string()),
        weekday: Set(sent.weekday),
        month_day: Set(sent.month_day),
        hour: Set(sent.hour),
        channel_id: Set(sent.channel_id),
        user_ids: Set(Some(sent.user_ids)),
        sections: Set(Some(sent.sections)),
        enabled: Set(sent.enabled),
        next_run_at: Set(next_run_at),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(shown(&schedule))).into_response())
}

/// `PUT /analytics/reports/{id}`: the next sending is worked out again.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ScheduleInPath { id }): Path<ScheduleInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let sent = schedule_in(&body).map_err(wrong_field)?;

    let guild_id = member.guild_id.as_str();
    let zone = reading_zone(db, guild_id, "").await?;
    let next_run_at = next_sending(&sent, zone, Utc::now().naive_utc());
    let kept = Entity::find_by_id(id.as_str())
        .filter(Column::GuildId.eq(guild_id))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let mut schedule: ActiveModel = kept.into();
    schedule.frequency = Set(sent.frequency.name().to_string());
    schedule.weekday = Set(sent.weekday);
    schedule.month_day = Set(sent.month_day);
    schedule.hour = Set(sent.hour);
    schedule.channel_id = Set(sent.channel_id);
    schedule.user_ids = Set(Some(sent.user_ids));
    schedule.sections = Set(Some(sent.sections));
    schedule.enabled = Set(sent.enabled);
    schedule.next_run_at = Set(next_run_at);
    schedule.update(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /analytics/reports/{id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ScheduleInPath { id }): Path<ScheduleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(id.as_str()))
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_found());
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
