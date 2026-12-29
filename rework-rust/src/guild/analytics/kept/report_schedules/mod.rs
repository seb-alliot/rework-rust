//! `/analytics/reports`: the statistics sent every week or every month, in a
//! channel or to members. The bot sends them when their day comes; here their
//! schedule is read and written, and one can be sent at once. The free plan has
//! none.
mod answers;
mod figures;
pub mod sent_report;

pub use answers::{SchedulesAnswer, ShownSchedule};
use runique::chrono_tz::Tz;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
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
use base_cache::shared_with_bot::forget_server_at_once;
use base_scheduling::calendar::Rhythm;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::iso_date, sent_values::number};
use entities_measures::analytics_report_schedule::{ActiveModel, Column, Entity, Model};
use form_shared::why_refused;
use guild_core::{
    access::{InGuild, Own},
    hold_server,
};
use guild_members::member_file::member_profile::reading_zone;

const MOST_PER_SERVER: u64 = 10;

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

/// The next sending after `now`, at the hour of the server's time zone.
fn next_sending(schedule: &Schedule, zone: Tz, now: NaiveDateTime) -> NaiveDateTime {
    Rhythm {
        is_monthly: matches!(schedule.frequency, Frequency::Monthly),
        weekday: schedule.weekday,
        month_day: schedule.month_day,
        hour: schedule.hour,
    }
    .next_after(now, zone)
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
    let schedules = search!(Entity => GuildId eq member.guild_id.as_str(), asc CreatedAt)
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
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let kept = search!(Entity => GuildId eq guild_id)
        .into_select()
        .count(&transaction)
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
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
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
    let kept = search!(Entity => Id eq id, GuildId eq guild_id)
        .first(db)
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
