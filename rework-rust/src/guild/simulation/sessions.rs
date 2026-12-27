//! `/simulation/sessions`: the exercises done, and how each incident was
//! answered.
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

use super::refused;
use base_web::{request::non_empty, response::Failure};
use base_writing::format::IsoDate;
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
pub struct SessionsAnswer<'a> {
    pub sessions: Vec<SessionInFull<'a>>,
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
    let sessions = sessions
        .iter()
        .map(|session| SessionInFull::of(session, &scenarios))
        .collect();
    Ok(Json(SessionsAnswer { sessions }).into_response())
}

#[derive(Deserialize)]
pub struct SessionInPath {
    session_id: String,
}

#[derive(Serialize)]
pub struct SessionAnswer<'a> {
    pub session: SessionInFull<'a>,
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
        .all(db);
    let scenarios = scenarios_of(db, std::slice::from_ref(&session));
    let (answers, scenarios) = tokio::try_join!(answers, scenarios)?;
    let session = SessionInFull {
        answers: Some(answers.iter().map(ListedAnswer::from).collect()),
        ..SessionInFull::of(&session, &scenarios)
    };
    Ok(Json(SessionAnswer { session }).into_response())
}

/// The title and the difficulty of some scenarios, by their identifier.
type Scenarios = HashMap<String, (String, String)>;

/// The scenarios `sessions` played.
async fn scenarios_of(db: &ADb, sessions: &[session::Model]) -> Result<Scenarios, DbErr> {
    if sessions.is_empty() {
        return Ok(Scenarios::new());
    }
    let scenarios = scenario::Entity::find()
        .select_only()
        .columns([
            scenario::Column::Id,
            scenario::Column::Title,
            scenario::Column::Difficulty,
        ])
        .filter(scenario::Column::Id.is_in(sessions.iter().map(|one| one.scenario_id.as_str())))
        .into_tuple::<(String, String, String)>()
        .all(db)
        .await?;
    Ok(scenarios
        .into_iter()
        .map(|(id, title, difficulty)| (id, (title, difficulty)))
        .collect())
}

/// The scenario a session played.
#[derive(Serialize)]
pub struct PlayedScenario<'a> {
    pub title: &'a str,
    pub difficulty: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInFull<'a> {
    #[serde(flatten)]
    session: ShownSession<'a>,
    scenario: Option<PlayedScenario<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    answers: Option<Vec<ListedAnswer<'a>>>,
}

impl<'a> SessionInFull<'a> {
    /// Without its answers.
    fn of(session: &'a session::Model, scenarios: &'a Scenarios) -> Self {
        let scenario = scenarios.get(&session.scenario_id);
        Self {
            session: session.into(),
            scenario: scenario.map(|(title, difficulty)| PlayedScenario { title, difficulty }),
            answers: None,
        }
    }
}

/// A session with every column.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSession<'a> {
    id: &'a str,
    guild_id: &'a str,
    scenario_id: &'a str,
    trainee_id: &'a str,
    trainee_name: &'a str,
    channel_id: &'a str,
    status: &'a str,
    current_step: i32,
    webhook_id: Option<&'a str>,
    posted_message_ids: &'a [String],
    score: i32,
    max_score: i32,
    score_percent: i32,
    correct_count: i32,
    partial_count: i32,
    missed_count: i32,
    average_response_ms: i32,
    advice: &'a [String],
    started_at: IsoDate,
    completed_at: Option<IsoDate>,
}

impl<'a> From<&'a session::Model> for ShownSession<'a> {
    fn from(session: &'a session::Model) -> Self {
        Self {
            id: &session.id,
            guild_id: &session.guild_id,
            scenario_id: &session.scenario_id,
            trainee_id: &session.trainee_id,
            trainee_name: &session.trainee_name,
            channel_id: &session.channel_id,
            status: &session.status,
            current_step: session.current_step,
            webhook_id: session.webhook_id.as_deref(),
            posted_message_ids: session.posted_message_ids.as_deref().unwrap_or_default(),
            score: session.score,
            max_score: session.max_score,
            score_percent: session.score_percent,
            correct_count: session.correct_count,
            partial_count: session.partial_count,
            missed_count: session.missed_count,
            average_response_ms: session.average_response_ms,
            advice: session.advice.as_deref().unwrap_or_default(),
            started_at: IsoDate(session.started_at),
            completed_at: session.completed_at.map(IsoDate),
        }
    }
}

/// How an incident was answered.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedAnswer<'a> {
    id: &'a str,
    session_id: &'a str,
    step_index: i32,
    step_id: &'a str,
    step_kind: &'a str,
    expected_action: &'a str,
    expected_minutes: Option<i32>,
    chosen_action: Option<&'a str>,
    chosen_minutes: Option<i32>,
    correct: bool,
    partially_correct: bool,
    points: i32,
    max_points: i32,
    slow: bool,
    reason: &'a str,
    response_ms: i32,
    posted_at: IsoDate,
    answered_at: Option<IsoDate>,
}

impl<'a> From<&'a answer::Model> for ListedAnswer<'a> {
    fn from(answer: &'a answer::Model) -> Self {
        Self {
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
            posted_at: IsoDate(answer.posted_at),
            answered_at: answer.answered_at.map(IsoDate),
        }
    }
}
