//! `GET /evaluations`: the latest evaluations of the staff, the last one of
//! each member, and the mean of their scores.
//!
//! Making an evaluation and commenting one stay with the bot.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    common::{format::iso_date, response::Failure},
    entities::{staff_evaluation as evaluation, staff_member},
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
};

/// The module, and its section.
const EVALUATIONS: &str = "evaluations";
const MOST_SHOWN: u64 = 100;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, EVALUATIONS)
        .await?
        .rights(EVALUATIONS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(EVALUATIONS));
    }

    let data_id = data_server(db, &member.guild_id).await;
    let evaluations = evaluation::Entity::find()
        .filter(evaluation::Column::GuildId.eq(data_id.as_str()))
        .order_by_desc(evaluation::Column::PeriodEnd)
        .limit(MOST_SHOWN)
        .all(db);
    let staff = staff_member::Entity::find()
        .select_only()
        .columns([
            staff_member::Column::UserId,
            staff_member::Column::DisplayName,
        ])
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<(String, Option<String>)>()
        .all(db);
    let (evaluations, staff) = tokio::try_join!(evaluations, staff)?;

    let mean = if evaluations.is_empty() {
        0
    } else {
        let total: i64 = evaluations
            .iter()
            .map(|evaluation| i64::from(evaluation.overall_score))
            .sum();
        (total as f64 / evaluations.len() as f64).round() as i64
    };
    // Sorted from the latest: the first of each member is their last one.
    let mut seen = HashSet::new();
    let latest: Vec<Value> = evaluations
        .iter()
        .filter(|evaluation| seen.insert(evaluation.staff_user_id.as_str()))
        .map(shown)
        .collect();
    let staff: Vec<Value> = staff
        .iter()
        .map(|(user_id, name)| json!({ "userId": user_id, "displayName": name }))
        .collect();
    let evaluations: Vec<Value> = evaluations.iter().map(shown).collect();
    Ok(Json(json!({
        "evaluations": evaluations,
        "latestByStaff": latest,
        "staffMembers": staff,
        "averageScore": mean,
    }))
    .into_response())
}

fn shown(evaluation: &evaluation::Model) -> Value {
    json!({
        "id": evaluation.id,
        "guildId": evaluation.guild_id,
        "staffUserId": evaluation.staff_user_id,
        "evaluatorId": evaluation.evaluator_id,
        "periodStart": iso_date(&evaluation.period_start),
        "periodEnd": iso_date(&evaluation.period_end),
        "totalMessages": evaluation.total_messages,
        "totalVoiceMinutes": evaluation.total_voice_minutes,
        "sanctionsHandled": evaluation.sanctions_handled,
        "ticketsResolved": evaluation.tickets_resolved,
        "meetingsAttended": evaluation.meetings_attended,
        "meetingsTotal": evaluation.meetings_total,
        "absenceDays": evaluation.absence_days,
        "activityScore": evaluation.activity_score,
        "moderationScore": evaluation.moderation_score,
        "presenceScore": evaluation.presence_score,
        "overallScore": evaluation.overall_score,
        "trend": evaluation.trend,
        "trendDelta": evaluation.trend_delta,
        "managerNote": evaluation.manager_note,
        "status": evaluation.status,
        "createdAt": iso_date(&evaluation.created_at),
        "updatedAt": iso_date(&evaluation.updated_at),
    })
}
