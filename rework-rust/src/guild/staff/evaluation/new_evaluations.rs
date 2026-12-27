//! `POST /evaluations/generate`: works out how each member of the staff did over
//! the last days, from what the database holds.
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};

use super::done_over_period::{Done, Period, done_by};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_team::{staff_evaluation as evaluation, staff_member};
use guild_core::{
    access::Own,
    features::sections::{Sections, admins_only},
    network::data_server,
};

/// The module, and its section.
const EVALUATIONS: &str = "evaluations";
/// What changes the trend of a score.
const NOTABLE_CHANGE: i32 = 5;

/// Evaluates the whole staff over the last `days`. A member who can't be is left
/// out.
pub async fn generate(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    days: i64,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = Sections::of(db, &member, EVALUATIONS).await?;
    if !member.access.can_manage_settings() && !sections.rights(EVALUATIONS).can_configure {
        return Err(admins_only());
    }

    let data_id = data_server(db, &member.guild_id).await;
    let staff: Vec<(String, String)> = staff_member::Entity::find()
        .select_only()
        .columns([staff_member::Column::Id, staff_member::Column::UserId])
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .into_tuple()
        .all(db)
        .await?;
    let period = Period::of_last(days);
    let done = match done_by(db, &data_id, &staff, &period).await {
        Ok(done) => done,
        Err(cause) => {
            tracing::error!(error = %cause, "évaluation du staff impossible");
            Vec::new()
        }
    };
    let mut count = 0;
    for ((_, account), done) in staff.iter().zip(&done) {
        match evaluate(db, &data_id, account, done, &period).await {
            Ok(()) => count += 1,
            Err(cause) => {
                tracing::error!(error = %cause, staff = account, "évaluation impossible");
            }
        }
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "count": count })).into_response())
}

/// Writes the evaluation of `account` from what they did.
async fn evaluate(
    db: &ADb,
    data_id: &str,
    account: &str,
    done: &Done,
    period: &Period,
) -> Result<(), DbErr> {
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
    .await?;
    Ok(())
}

/// Up to 100.
fn score(points: f64) -> i32 {
    rounded(points).min(100)
}

/// Halves go up, as in JavaScript.
fn rounded(points: f64) -> i32 {
    (points + 0.5).floor() as i32
}
