//! `POST /evaluations/generate`: works out how the members of the staff did over the
//! last days, from what the database holds; and the note a manager adds to one. The bot
//! makes them the same way for `/evaluations`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::Condition,
};

use super::{
    done_over_period::{Done, Period, done_by},
    evaluations::ShownEvaluation,
};

use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::number;
use entities_team::{staff_evaluation as evaluation, staff_member};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{Sections, admins_only},
    network::data_server_of,
};

/// The module, and its section.
const EVALUATIONS: &str = "evaluations";
/// What changes the trend of a score.
const NOTABLE_CHANGE: i32 = 5;
const USUAL_DAYS: f64 = 30.0;
const MOST_DAYS: i64 = 365;

/// Refuses who may not write in the section.
async fn enter_to_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let sections = Sections::of(db, member, EVALUATIONS).await?;
    if !member.access.can_manage_settings() && !sections.rights(EVALUATIONS).can_configure {
        return Err(admins_only());
    }
    Ok(())
}

/// The server whose staff `guild_id` evaluates.
async fn staff_server(db: &ADb, guild_id: &str) -> String {
    data_server_of(db, guild_id, evaluation::Entity).await
}

/// `POST /evaluations/generate`: `{ staffUserId?, periodDays? }`, one member of the
/// staff, named by their line or their account, or all of them.
pub async fn generate_asked(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_write(db, &member).await?;
    let days = number(sent.get("periodDays")).unwrap_or(USUAL_DAYS).floor();
    let days = if days == 0.0 { USUAL_DAYS } else { days } as i64;
    let asked = sent.get("staffUserId").and_then(Value::as_str);
    let answer = match asked.filter(|asked| !asked.is_empty()) {
        Some(asked) => {
            let made = evaluate_one(db, &member.guild_id, asked, days).await?;
            json!(ShownEvaluation::from(&made))
        }
        None => {
            let made = evaluate_staff(db, &member.guild_id, days).await?;
            let shown: Vec<ShownEvaluation> = made.iter().map(ShownEvaluation::from).collect();
            json!({ "evaluations": shown, "count": made.len() })
        }
    };
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(answer).into_response())
}

/// Evaluates the whole staff over the last `days`.
pub async fn generate(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    days: i64,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_write(db, &member).await?;
    let made = evaluate_staff(db, &member.guild_id, days).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "count": made.len() })).into_response())
}

/// The line and the account of the members of the staff, those `named` only.
async fn lines_of(
    db: &ADb,
    data_id: &str,
    named: Option<Condition>,
) -> Result<Vec<(String, String)>, DbErr> {
    search!(staff_member::Entity => GuildId eq data_id, asc CreatedAt)
        .filter(named.unwrap_or_else(Condition::all))
        .into_select()
        .select_only()
        .columns([staff_member::Column::Id, staff_member::Column::UserId])
        .into_tuple()
        .all(db)
        .await
}

/// Evaluates over the last `days` whoever `asked` names, by their account or by their line
/// in the staff.
pub async fn evaluate_one(
    db: &ADb,
    guild_id: &str,
    asked: &str,
    days: i64,
) -> Result<evaluation::Model, DbErr> {
    let period = Period::of_last(days.clamp(1, MOST_DAYS));
    let data_id = staff_server(db, guild_id).await;
    let named = Condition::any()
        .add(staff_member::Column::UserId.eq(asked))
        .add(staff_member::Column::Id.eq(asked));
    let known = lines_of(db, &data_id, Some(named)).await?;
    // Someone who left the staff is still evaluated on their account.
    let known = known.into_iter().next();
    let staff = [known.unwrap_or_else(|| (asked.to_string(), asked.to_string()))];
    let done = done_by(db, guild_id, &staff, &period).await?;
    let [(_, account)] = &staff;
    evaluate(db, &data_id, account, &done[0], &period).await
}

/// Evaluates the whole staff over the last `days`. A member who can't be is left out.
pub async fn evaluate_staff(
    db: &ADb,
    guild_id: &str,
    days: i64,
) -> Result<Vec<evaluation::Model>, DbErr> {
    let period = Period::of_last(days.clamp(1, MOST_DAYS));
    let data_id = staff_server(db, guild_id).await;
    let staff = lines_of(db, &data_id, None).await?;
    let done = done_by(db, guild_id, &staff, &period).await?;
    let mut made = Vec::with_capacity(done.len());
    for ((_, account), done) in staff.iter().zip(&done) {
        match evaluate(db, &data_id, account, done, &period).await {
            Ok(evaluation) => made.push(evaluation),
            Err(cause) => {
                tracing::error!(error = %cause, staff = account, "évaluation impossible");
            }
        }
    }
    Ok(made)
}

#[derive(Deserialize)]
pub struct EvaluationInPath {
    pub evaluation_id: String,
}

/// `PATCH /evaluations/{evaluation_id}`: `{ managerNote }`, which publishes it.
pub async fn add_note(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(EvaluationInPath { evaluation_id }): Path<EvaluationInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_write(db, &member).await?;
    let note = match sent.get("managerNote") {
        Some(Value::String(note)) => Some(note.clone()),
        Some(Value::Null) => None,
        _ => {
            let why = "api.evaluation_note_missing";
            return Err(Failure::wrong(why));
        }
    };
    let published = publish_note(db, &member.guild_id, &evaluation_id, note).await?;
    let Some(published) = published else {
        return Err(Failure::named(StatusCode::NOT_FOUND, "fail_not_found", &[]));
    };
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(ShownEvaluation::from(&published)).into_response())
}

/// Puts the `note` of a manager on an evaluation, which publishes it; `None` when the
/// server has no such evaluation.
pub async fn publish_note(
    db: &ADb,
    guild_id: &str,
    evaluation_id: &str,
    note: Option<String>,
) -> Result<Option<evaluation::Model>, DbErr> {
    let data_id = staff_server(db, guild_id).await;
    let published = evaluation::Entity::update_many()
        .set(evaluation::ActiveModel {
            manager_note: Set(note),
            status: Set("PUBLISHED".to_string()),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(evaluation::Column::Id.eq(evaluation_id))
        .filter(evaluation::Column::GuildId.eq(data_id))
        .exec_with_returning(db)
        .await?;
    Ok(published.into_iter().next())
}

/// Writes the evaluation of `account` from what they did.
async fn evaluate(
    db: &ADb,
    data_id: &str,
    account: &str,
    done: &Done,
    period: &Period,
) -> Result<evaluation::Model, DbErr> {
    let absence_days = done.absence_days;
    let days = period.days as f64;
    let active_days = (days - absence_days).max(1.0);
    let messages_a_day = f64::from(done.messages) / active_days;
    let voice_a_day = f64::from(done.voice_minutes) / active_days;
    let activity_score = score((messages_a_day * 5.0).min(50.0) + voice_a_day.min(50.0));
    let moderation_score = score(f64::from(done.sanctions + done.tickets) * 5.0);
    let attendance = if done.meetings_total > 0 {
        f64::from(done.meetings_attended) / f64::from(done.meetings_total)
    } else {
        1.0
    };
    let presence_score = score(attendance * 60.0 + (1.0 - absence_days / days) * 40.0);
    let overall_score = rounded(
        f64::from(activity_score) * 0.4
            + f64::from(moderation_score) * 0.3
            + f64::from(presence_score) * 0.3,
    );
    let trend_delta = done
        .previous_score
        .map_or(0, |previous| overall_score - previous);
    let trend = if trend_delta > NOTABLE_CHANGE {
        "UP"
    } else if trend_delta < -NOTABLE_CHANGE {
        "DOWN"
    } else {
        "STABLE"
    };

    evaluation::ActiveModel {
        guild_id: Set(data_id.to_string()),
        staff_user_id: Set(account.to_string()),
        period_start: Set(period.start),
        period_end: Set(period.end),
        total_messages: Set(done.messages),
        total_voice_minutes: Set(done.voice_minutes),
        sanctions_handled: Set(done.sanctions),
        tickets_resolved: Set(done.tickets),
        meetings_attended: Set(done.meetings_attended),
        meetings_total: Set(done.meetings_total),
        absence_days: Set(absence_days as i32),
        activity_score: Set(activity_score),
        moderation_score: Set(moderation_score),
        presence_score: Set(presence_score),
        overall_score: Set(overall_score),
        trend: Set(trend.to_string()),
        trend_delta: Set(trend_delta),
        ..Default::default()
    }
    .insert(db)
    .await
}

/// Up to 100.
fn score(points: f64) -> i32 {
    rounded(points).min(100)
}

/// Halves go up, as in JavaScript.
fn rounded(points: f64) -> i32 {
    (points + 0.5).floor() as i32
}
