//! `/analytics/reports`: the statistics sent every week or every month, in a
//! channel or to members. The bot writes and sends them; here their schedule
//! is read and written. The free plan has none.
mod answers;

pub use answers::{SchedulesAnswer, ShownSchedule};
use chrono::{Datelike, NaiveDate, NaiveTime, Offset, TimeDelta, TimeZone};
use chrono_tz::Tz;
use runique::prelude::serde_json::{Value, json};
use runique::{
    http::request::Request as Page,
    prelude::*,
    translation::{t, tf},
};

use crate::{
    discord_id, discord_ids, enter, enter_to_configure,
    formulaires::{Frequency, ReportSchedule, Schedule, Time},
    is_on_free_plan, paid_plan_only, rounded,
};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        web::{request::JsonBody, response::Failure, sent_values::number},
        writing::format::iso_date,
    },
};
use entities_measures::analytics_report_schedule::{ActiveModel, Column, Entity, Model};
use form_shared::why_refused;
use guild_core::access::{InGuild, Own};
use guild_members::member_file::member_profile::reading_zone;

const MOST_PER_SERVER: u64 = 10;
/// The days looked ahead for the next sending: two months.
const DAYS_AHEAD: i64 = 62;

#[derive(Deserialize)]
pub struct ScheduleInPath {
    id: String,
}

/// A whole number brought back within the limits of `time`, the usual one when
/// none was sent.
fn whole_number_within(sent: Option<&Value>, time: Time) -> i32 {
    let (limits, usual) = time;
    number(sent).map_or(usual, |number| {
        rounded(number).clamp(f64::from(*limits.start()), f64::from(*limits.end())) as i32
    })
}

/// The schedule in `body`, or the name of the first field that is wrong.
fn schedule_in(body: &Value) -> Result<Schedule, &'static str> {
    let frequency = body.get("frequency").and_then(Value::as_str);
    let frequency = frequency.and_then(Frequency::named).ok_or("frequency")?;
    let channel_id = discord_id(body.get("channelId"));
    let user_ids = discord_ids(body.get("userIds"), ReportSchedule::MOST_MEMBERS_TOLD);
    if channel_id.is_none() && user_ids.is_empty() {
        return Err("recipients");
    }
    let sections = body.get("sections").and_then(Value::as_array);
    let sections = sections.into_iter().flatten().filter_map(Value::as_str);
    Ok(Schedule {
        frequency,
        weekday: whole_number_within(body.get("weekday"), ReportSchedule::WEEKDAYS),
        month_day: whole_number_within(body.get("monthDay"), ReportSchedule::MONTH_DAYS),
        hour: whole_number_within(body.get("hour"), ReportSchedule::HOURS),
        channel_id,
        user_ids,
        sections: ReportSchedule::sections_among(sections),
        enabled: body.get("enabled") != Some(&Value::Bool(false)),
    })
}

/// The instant the clocks of `zone` show `hour` on `day`. The offset is read
/// again at the instant found: on the day the clocks change, the morning
/// hasn't the evening's.
pub fn instant_of(zone: Tz, day: NaiveDate, hour: i32) -> NaiveDateTime {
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
        json!({ "error": t(ReportSchedule::INVALID), "field": field }),
    )
}

fn not_found() -> Failure {
    let why = t("api.analytics_report_not_found");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

fn schedule_as_json(schedule: &Model) -> ShownSchedule<'_> {
    ShownSchedule {
        id: &schedule.id,
        guild_id: &schedule.guild_id,
        frequency: &schedule.frequency,
        weekday: schedule.weekday,
        month_day: schedule.month_day,
        hour: schedule.hour,
        channel_id: schedule.channel_id.as_deref(),
        user_ids: schedule.user_ids.as_deref().unwrap_or_default(),
        sections: schedule.sections.as_deref().unwrap_or_default(),
        enabled: schedule.enabled,
        next_run_at: iso_date(&schedule.next_run_at),
        last_sent_at: schedule.last_sent_at.as_ref().map(iso_date),
        created_by_id: &schedule.created_by_id,
        created_at: iso_date(&schedule.created_at),
        updated_at: iso_date(&schedule.updated_at),
    }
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
    let schedules: Vec<_> = schedules.iter().map(schedule_as_json).collect();
    Ok(Json(SchedulesAnswer { schedules }).into_response())
}

async fn insert(engine: &AEngine, member: &InGuild, sent: Schedule) -> Result<Model, Failure> {
    let db = &engine.db;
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
    forget_server_at_once(engine, guild_id).await;
    Ok(schedule)
}

/// Changes the schedule `id`, whose next sending is worked out again.
async fn update(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    sent: Schedule,
) -> Result<(), Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let zone = reading_zone(db, guild_id, "").await?;
    let next_run_at = next_sending(&sent, zone, Utc::now().naive_utc());
    let kept = Entity::find_by_id(id)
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
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}

/// Saves the schedule `sent` from the page: the schedule `id`, or a new one without
/// it. Not by `save`: its next sending depends on what was written, once checked.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    id: Option<&str>,
    sent: ReportSchedule,
    request: &Page,
) -> Result<(), Failure> {
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };
    enter_to_configure(&engine.db, member).await?;
    let schedule = form.schedule().ok_or_else(|| wrong_field("frequency"))?;
    match id {
        Some(id) => update(engine, member, id, schedule).await,
        None => insert(engine, member, schedule).await.map(|_| ()),
    }
}

/// `POST /analytics/reports`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter_to_configure(&engine.db, &member).await?;
    let sent = schedule_in(&body).map_err(wrong_field)?;
    let schedule = insert(&engine, &member, sent).await?;
    Ok((StatusCode::CREATED, Json(schedule_as_json(&schedule))).into_response())
}

/// `PUT /analytics/reports/{id}`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ScheduleInPath { id }): Path<ScheduleInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    enter_to_configure(&engine.db, &member).await?;
    let sent = schedule_in(&body).map_err(wrong_field)?;
    update(&engine, &member, &id, sent).await?;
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
