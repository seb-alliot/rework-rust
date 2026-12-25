//! `/simulation/sessions`: the exercises done, and how each incident was
//! answered.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::refused;
use base::common::{
    web::{request::non_empty, response::Failure},
    writing::format::iso_date,
};
use entities_team::{
    simulation_answer as answer, simulation_scenario as scenario, simulation_session as session,
};
use guild_core::{access::InGuild, network::data_server};

const USUAL_PAGE: f64 = 25.0;
const LONGEST_PAGE: f64 = 100.0;

#[derive(Deserialize)]
pub struct Asked {
    /// Only the sessions of this moderator.
    #[serde(default, rename = "traineeId", deserialize_with = "non_empty")]
    trainee_id: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    take: Option<String>,
}

#[derive(Serialize)]
pub struct SessionsAnswer {
    pub sessions: Vec<Value>,
}

/// `GET /simulation/sessions`: the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    // What isn't a number, or is 0, gives the usual page.
    let take = asked
        .take
        .as_deref()
        .and_then(|take| take.trim().parse::<f64>().ok());
    let take = take
        .filter(|take| take.is_finite() && *take != 0.0)
        .unwrap_or(USUAL_PAGE)
        .trunc()
        .clamp(1.0, LONGEST_PAGE) as u64;
    let mut sessions = session::Entity::find()
        .filter(session::Column::GuildId.eq(data_id))
        .order_by_desc(session::Column::StartedAt)
        .limit(take);
    if let Some(trainee_id) = asked.trainee_id {
        sessions = sessions.filter(session::Column::TraineeId.eq(trainee_id));
    }
    let sessions = sessions.all(db).await?;
    let scenarios = scenarios_of(db, &sessions).await?;
    let sessions: Vec<_> = sessions
        .iter()
        .map(|session| session_as_json(session, &scenarios))
        .collect();
    Ok(Json(SessionsAnswer { sessions }).into_response())
}

#[derive(Deserialize)]
pub struct SessionInPath {
    session_id: String,
}

#[derive(Serialize)]
pub struct SessionAnswer {
    pub session: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedAnswer<'a> {
    pub id: &'a str,
    pub session_id: &'a str,
    pub step_index: i32,
    pub step_id: &'a str,
    pub step_kind: &'a str,
    pub expected_action: &'a str,
    pub expected_minutes: Option<i32>,
    pub chosen_action: Option<&'a str>,
    pub chosen_minutes: Option<i32>,
    pub correct: bool,
    pub partially_correct: bool,
    pub points: i32,
    pub max_points: i32,
    pub slow: bool,
    pub reason: &'a str,
    pub response_ms: i32,
    pub posted_at: String,
    pub answered_at: Option<String>,
}

/// `GET /simulation/sessions/{session_id}`: a session and its answers, in the
/// order of the incidents.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SessionInPath { session_id }): Path<SessionInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let session = session::Entity::find_by_id(session_id)
        .filter(session::Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.simulation_session_not_found"))?;
    let answers = answer::Entity::find()
        .filter(answer::Column::SessionId.eq(session.id.as_str()))
        .order_by_asc(answer::Column::StepIndex)
        .all(db)
        .await?;
    let scenarios = scenarios_of(db, std::slice::from_ref(&session)).await?;
    let answers: Vec<_> = answers
        .iter()
        .map(|answer| ListedAnswer {
            id: &answer.id,
            session_id: &answer.session_id,
            step_index: answer.step_index,
            step_id: &answer.step_id,
            step_kind: &answer.step_kind,
            expected_action: &answer.expected_action,
            expected_minutes: answer.expected_minutes,
            chosen_action: answer.chosen_action.as_deref(),
            chosen_minutes: answer.chosen_minutes,
            correct: answer.correct,
            partially_correct: answer.partially_correct,
            points: answer.points,
            max_points: answer.max_points,
            slow: answer.slow,
            reason: &answer.reason,
            response_ms: answer.response_ms,
            posted_at: iso_date(&answer.posted_at),
            answered_at: answer.answered_at.as_ref().map(iso_date),
        })
        .collect();
    let mut shown = session_as_json(&session, &scenarios);
    shown["answers"] = json!(answers);
    Ok(Json(SessionAnswer { session: shown }).into_response())
}

/// The title and the difficulty of the scenarios `sessions` played.
async fn scenarios_of(
    db: &ADb,
    sessions: &[session::Model],
) -> Result<Vec<(String, String, String)>, DbErr> {
    if sessions.is_empty() {
        return Ok(Vec::new());
    }
    scenario::Entity::find()
        .select_only()
        .columns([
            scenario::Column::Id,
            scenario::Column::Title,
            scenario::Column::Difficulty,
        ])
        .filter(scenario::Column::Id.is_in(sessions.iter().map(|one| one.scenario_id.as_str())))
        .into_tuple()
        .all(db)
        .await
}

#[derive(Serialize)]
pub struct ListedSession<'a> {
    pub title: &'a str,
    pub difficulty: &'a str,
}

fn session_as_json(session: &session::Model, scenarios: &[(String, String, String)]) -> Value {
    let scenario = scenarios
        .iter()
        .find(|(id, ..)| *id == session.scenario_id)
        .map(|(_, title, difficulty)| ListedSession { title, difficulty });
    json!({
        "id": session.id,
        "guildId": session.guild_id,
        "scenarioId": session.scenario_id,
        "traineeId": session.trainee_id,
        "traineeName": session.trainee_name,
        "channelId": session.channel_id,
        "status": session.status,
        "currentStep": session.current_step,
        "webhookId": session.webhook_id,
        "postedMessageIds": session.posted_message_ids.as_deref().unwrap_or_default(),
        "score": session.score,
        "maxScore": session.max_score,
        "scorePercent": session.score_percent,
        "correctCount": session.correct_count,
        "partialCount": session.partial_count,
        "missedCount": session.missed_count,
        "averageResponseMs": session.average_response_ms,
        "advice": session.advice.as_deref().unwrap_or_default(),
        "startedAt": iso_date(&session.started_at),
        "completedAt": session.completed_at.as_ref().map(iso_date),
        "scenario": scenario,
    })
}
