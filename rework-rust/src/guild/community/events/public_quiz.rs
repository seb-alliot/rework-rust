//! `GET /api/public/guilds/{guild_id}/quizzes/{event_id}`: a running quiz as
//! its players' page and its big screen show it, with the visitor's own
//! answer when they are signed in.
use runique::{
    axum::http::Extensions,
    prelude::{Serialize, serde_json::Value, *},
};

use super::EVENTS;
use base_auth::session::session_of;
use base_web::{limits::rate_limiter, request::VisitorIp, response::Failure};
use base_writing::format::{is_discord_id, is_public_id, iso_date};
use entities_community_life::{
    event::{self, EventType},
    event_participant as participant, event_quiz_question as question,
    event_quiz_response as response,
};
use guild_core::{
    features,
    network::data_server_of,
    public_page::{ShownServer, shown_server},
};

/// A whole room behind one address reloads every 3 seconds: 1200 a minute.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(1200, 60));

const NEVER_KEPT: [(&str, &str); 1] = [("cache-control", "no-store")];
const MOST_LEADERS: u64 = 10;
const DRAFT: &str = "DRAFT";
pub const ONGOING: &str = "ONGOING";
const COMPLETED: &str = "COMPLETED";

#[derive(Deserialize)]
pub struct QuizInPath {
    pub(crate) guild_id: String,
    pub(crate) event_id: String,
}

/// Whether the events run on the server.
pub(crate) async fn runs(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let known = features::of_server_named(db, guild_id).await?;
    Ok(known.is_some_and(|(.., running)| running.get(EVENTS) == Some(&true)))
}

pub fn options_of(question: &question::Model) -> &[Value] {
    question.options.as_array().map_or(&[], Vec::as_slice)
}

/// An answer as it is read: a text, alone or beside its emoji.
pub fn label(option: &Value) -> &str {
    let text = option.as_str().or_else(|| option.get("text")?.as_str());
    text.unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LeaderboardLine {
    user_id: String,
    name: Option<String>,
    score: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QuizState<'a> {
    #[serde(flatten)]
    server: ShownServer,
    event: ShownQuiz<'a>,
    total_questions: usize,
    answered_count: usize,
    current: Option<RunningQuestion<'a>>,
    previous: Option<ClosedQuestion<'a>>,
    leaderboard: Vec<LeaderboardLine>,
}

#[derive(Serialize)]
struct ShownQuiz<'a> {
    id: &'a str,
    title: &'a str,
    description: Option<&'a str>,
    status: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunningQuestion<'a> {
    id: &'a str,
    /// From 1.
    number: usize,
    text: &'a str,
    options: &'a Value,
    image_url: Option<&'a str>,
    started_at: Option<String>,
    my_answer: Option<i32>,
}

#[derive(Serialize)]
struct ClosedQuestion<'a> {
    text: &'a str,
    answer: Option<&'a Value>,
}

/// The quiz at this address, for a visitor who doesn't ask too often. The
/// server's filter keeps a quiz from being read or played from another
/// server's address; a draft stays private.
pub(crate) async fn running_quiz(
    db: &ADb,
    visitor: &VisitorIp,
    guild_id: &str,
    event_id: &str,
) -> Result<event::Model, Failure> {
    let refused = |status, key| Failure::because(status, key);
    if !is_discord_id(guild_id) || !is_public_id(event_id) {
        let key = "api.quiz_address_invalid";
        return Err(refused(StatusCode::BAD_REQUEST, key));
    }
    if !READS.is_allowed(&visitor.key()) {
        let key = "api.too_many_requests_later";
        return Err(refused(StatusCode::TOO_MANY_REQUESTS, key));
    }
    let data_id = data_server_of(db, guild_id, event::Entity).await;
    let event = search!(event::Entity =>
        Id eq event_id, GuildId eq data_id, Kind eq EventType::Quiz)
    .first(db)
    .await?
    .filter(|event| event.status.db_value() != DRAFT);
    match event {
        Some(event) if runs(db, guild_id).await? => Ok(event),
        _ => Err(refused(StatusCode::NOT_FOUND, "api.public_quiz_not_found")),
    }
}

/// The players with the best scores, the first to sign up first when equal.
async fn leaders_of(db: &ADb, event_id: &str) -> Result<Vec<LeaderboardLine>, DbErr> {
    let leaders = search!(participant::Entity => EventId eq event_id, desc Score, asc CreatedAt)
        .into_select()
        .select_only()
        .columns([
            participant::Column::UserId,
            participant::Column::Username,
            participant::Column::Score,
        ])
        .limit(MOST_LEADERS)
        .into_tuple::<(String, Option<String>, i32)>()
        .all(db)
        .await?;
    let lines = leaders.into_iter();
    Ok(lines
        .map(|(user_id, name, score)| LeaderboardLine {
            user_id,
            name,
            score,
        })
        .collect())
}

/// The option `viewer` chose for the question `question_id`.
async fn answer_of(
    db: &ADb,
    event_id: &str,
    question_id: &str,
    viewer: String,
) -> Result<Option<i32>, DbErr> {
    let me = search!(participant::Entity => EventId eq event_id, UserId eq viewer)
        .into_select()
        .select_only()
        .column(participant::Column::Id)
        .into_tuple::<String>()
        .all(db)
        .await?;
    if me.is_empty() {
        return Ok(None);
    }
    search!(response::Entity => QuestionId eq question_id, ParticipantId in (me))
        .into_select()
        .select_only()
        .column(response::Column::OptionIndex)
        .into_tuple::<i32>()
        .one(db)
        .await
}

/// `GET /api/public/guilds/{guild_id}/quizzes/{event_id}`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    request: Extensions,
    Path(QuizInPath { guild_id, event_id }): Path<QuizInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let event = running_quiz(db, &visitor, &guild_id, &event_id).await?;
    // A session that can't be read is a visitor who isn't signed in.
    let viewer = session_of(&request)
        .await
        .ok()
        .flatten()
        .map(|session| session.user_id);
    let server = shown_server(&guild_id).await;

    let questions =
        search!(question::Entity => EventId eq event_id.as_str(), asc SortOrder).all(db);
    let (questions, leaderboard) = tokio::try_join!(questions, leaders_of(db, &event_id))?;
    let current_at = questions
        .iter()
        .position(|question| question.status.db_value() == ONGOING);
    let current = current_at.map(|at| &questions[at]);
    let completed = || {
        questions
            .iter()
            .filter(|question| question.status.db_value() == COMPLETED)
    };
    // The question before the running one, else the last one closed.
    let previous = match current_at {
        Some(at) => at.checked_sub(1).map(|before| &questions[before]),
        None => completed().next_back(),
    };

    // The visitor's answer to the running question.
    let my_answer = match (current, viewer) {
        (Some(current), Some(viewer)) => answer_of(db, &event_id, &current.id, viewer).await?,
        _ => None,
    };

    let state = QuizState {
        server,
        event: ShownQuiz {
            id: &event.id,
            title: &event.title,
            description: event.description.as_deref(),
            status: event.status.db_value(),
        },
        total_questions: questions.len(),
        answered_count: completed().count(),
        current: current
            .zip(current_at)
            .map(|(current, at)| RunningQuestion {
                id: &current.id,
                number: at + 1,
                text: &current.text,
                options: &current.options,
                image_url: current.image_url.as_deref(),
                started_at: current.start_time.as_ref().map(iso_date),
                my_answer,
            }),
        previous: previous.map(|previous| ClosedQuestion {
            text: &previous.text,
            answer: usize::try_from(previous.correct_option_index)
                .ok()
                .and_then(|at| options_of(previous).get(at)),
        }),
        leaderboard,
    };
    Ok((NEVER_KEPT, Json(state)).into_response())
}
