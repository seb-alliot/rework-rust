//! `GET /evaluations`: the latest evaluations of the staff, the last one of
//! each member, and the mean of their scores.
//!
//! The dashboard makes them in Rust: `new_evaluations.rs`.
use runique::prelude::Serialize;
use runique::prelude::*;

use base::common::{web::response::Failure, writing::format::iso_date};
use entities_team::{staff_evaluation as evaluation, staff_member};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

/// The module, and its section.
const EVALUATIONS: &str = "evaluations";
const MOST_SHOWN: u64 = 100;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationsAnswer<'a> {
    pub evaluations: Vec<ShownEvaluation<'a>>,
    pub latest_by_staff: Vec<ShownEvaluation<'a>>,
    pub staff_members: Vec<ListedStaff<'a>>,
    pub average_score: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedStaff<'a> {
    pub user_id: &'a str,
    pub display_name: Option<&'a str>,
}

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
    let latest: Vec<_> = evaluations
        .iter()
        .filter(|evaluation| seen.insert(evaluation.staff_user_id.as_str()))
        .map(evaluation_as_json)
        .collect();
    let staff: Vec<_> = staff
        .iter()
        .map(|(user_id, name)| ListedStaff {
            user_id,
            display_name: name.as_deref(),
        })
        .collect();
    let evaluations: Vec<_> = evaluations.iter().map(evaluation_as_json).collect();
    Ok(Json(EvaluationsAnswer {
        evaluations,
        latest_by_staff: latest,
        staff_members: staff,
        average_score: mean,
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvaluation<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub staff_user_id: &'a str,
    pub evaluator_id: Option<&'a str>,
    pub period_start: String,
    pub period_end: String,
    pub total_messages: i32,
    pub total_voice_minutes: i32,
    pub sanctions_handled: i32,
    pub tickets_resolved: i32,
    pub meetings_attended: i32,
    pub meetings_total: i32,
    pub absence_days: i32,
    pub activity_score: i32,
    pub moderation_score: i32,
    pub presence_score: i32,
    pub overall_score: i32,
    pub trend: &'a str,
    pub trend_delta: i32,
    pub manager_note: Option<&'a str>,
    pub status: &'a str,
    pub created_at: String,
    pub updated_at: String,
}

fn evaluation_as_json(evaluation: &evaluation::Model) -> ShownEvaluation<'_> {
    ShownEvaluation {
        id: &evaluation.id,
        guild_id: &evaluation.guild_id,
        staff_user_id: &evaluation.staff_user_id,
        evaluator_id: evaluation.evaluator_id.as_deref(),
        period_start: iso_date(&evaluation.period_start),
        period_end: iso_date(&evaluation.period_end),
        total_messages: evaluation.total_messages,
        total_voice_minutes: evaluation.total_voice_minutes,
        sanctions_handled: evaluation.sanctions_handled,
        tickets_resolved: evaluation.tickets_resolved,
        meetings_attended: evaluation.meetings_attended,
        meetings_total: evaluation.meetings_total,
        absence_days: evaluation.absence_days,
        activity_score: evaluation.activity_score,
        moderation_score: evaluation.moderation_score,
        presence_score: evaluation.presence_score,
        overall_score: evaluation.overall_score,
        trend: &evaluation.trend,
        trend_delta: evaluation.trend_delta,
        manager_note: evaluation.manager_note.as_deref(),
        status: &evaluation.status,
        created_at: iso_date(&evaluation.created_at),
        updated_at: iso_date(&evaluation.updated_at),
    }
}
