//! `GET /api/public/guilds/{guild_id}/quizzes/{event_id}`: a running quiz as
//! its players' page and its big screen show it, with the visitor's own
//! answer when they are signed in. Answering stays with the bot.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{axum::http::HeaderMap, prelude::*, translation::t, utils::aliases::ADb};

use super::EVENTS;
use base::{
    auth::session::session_of,
    common::{
        web::{
            limits::rate_limiter,
            request::VisitorIp,
            response::{Failure, json_error},
        },
        writing::format::{is_discord_id, is_public_id, iso_date, merged},
    },
    discord::people::identities,
};
use entities_community_life::{
    event::{self, EventType},
    event_participant as participant, event_quiz_question as question,
    event_quiz_response as response,
};
use entities_servers::guild;
use guild_core::{features, network::data_server};

/// A whole room behind one address reloads every 3 seconds: 1200 a minute.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(1200, 60));

const NEVER_KEPT: [(&str, &str); 1] = [("cache-control", "no-store")];
const MOST_LEADERS: u64 = 10;
const ICON_SIZE: u16 = 128;
const USUAL_SERVER_NAME: &str = "Kotbo Server";
const DRAFT: &str = "DRAFT";
const ONGOING: &str = "ONGOING";
const COMPLETED: &str = "COMPLETED";

#[derive(Deserialize)]
pub struct QuizInPath {
    guild_id: String,
    event_id: String,
}

/// Whether the events run on the server.
pub(crate) async fn runs(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let Some(known) = guild::Entity::find_by_id(guild_id.to_string())
        .one(db)
        .await?
    else {
        return Ok(false);
    };
    let (_, running) = features::of_server(db, &known).await?;
    Ok(running.get(EVENTS) == Some(&true))
}

fn options_of(question: &question::Model) -> &[Value] {
    question.options.as_array().map_or(&[], Vec::as_slice)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardLine {
    pub user_id: String,
    pub name: Option<String>,
    pub score: i32,
}

/// `GET /api/public/guilds/{guild_id}/quizzes/{event_id}`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    headers: HeaderMap,
    Path(QuizInPath { guild_id, event_id }): Path<QuizInPath>,
) -> Result<Response, Failure> {
    if !is_discord_id(&guild_id) || !is_public_id(&event_id) {
        let why = t("api.quiz_address_invalid");
        return Ok(json_error(StatusCode::BAD_REQUEST, &why));
    }
    if !READS.is_allowed(&visitor.key()) {
        let why = t("api.too_many_requests_later");
        return Ok(json_error(StatusCode::TOO_MANY_REQUESTS, &why));
    }
    let db = &engine.db;

    // The server's filter keeps a quiz from being read from another server's
    // address; a draft stays private.
    let data_id = data_server(db, &guild_id).await;
    let event = event::Entity::find_by_id(event_id.as_str())
        .filter(event::Column::GuildId.eq(data_id))
        .filter(event::Column::Kind.eq(EventType::Quiz))
        .one(db)
        .await?
        .filter(|event| event.status.db_value() != DRAFT);
    let event = match event {
        Some(event) if runs(db, &guild_id).await? => event,
        _ => {
            let why = t("api.public_quiz_not_found");
            return Ok(json_error(StatusCode::NOT_FOUND, &why));
        }
    };
    // A session that can't be read is a visitor who isn't signed in.
    let viewer = session_of(Some(&engine), &headers)
        .await
        .ok()
        .flatten()
        .map(|session| session.user_id);
    let (name, icon) = match identities::of_server(&guild_id, ICON_SIZE).await {
        Some((name, icon)) if !name.is_empty() => (name, icon),
        Some((_, icon)) => (USUAL_SERVER_NAME.to_string(), icon),
        None => (USUAL_SERVER_NAME.to_string(), None),
    };

    let questions = question::Entity::find()
        .filter(question::Column::EventId.eq(event_id.as_str()))
        .order_by_asc(question::Column::SortOrder)
        .all(db)
        .await?;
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

    let leaders = participant::Entity::find()
        .select_only()
        .columns([
            participant::Column::UserId,
            participant::Column::Username,
            participant::Column::Score,
        ])
        .filter(participant::Column::EventId.eq(event_id.as_str()))
        .order_by_desc(participant::Column::Score)
        .order_by_asc(participant::Column::CreatedAt)
        .limit(MOST_LEADERS)
        .into_tuple::<(String, Option<String>, i32)>()
        .all(db)
        .await?;
    // The visitor's answer to the running question.
    let my_answer = match (current, viewer) {
        (Some(current), Some(viewer)) => {
            let me = participant::Entity::find()
                .select_only()
                .column(participant::Column::Id)
                .filter(participant::Column::EventId.eq(event_id.as_str()))
                .filter(participant::Column::UserId.eq(viewer))
                .into_tuple::<String>()
                .all(db)
                .await?;
            if me.is_empty() {
                None
            } else {
                response::Entity::find()
                    .select_only()
                    .column(response::Column::OptionIndex)
                    .filter(response::Column::QuestionId.eq(current.id.as_str()))
                    .filter(response::Column::ParticipantId.is_in(me))
                    .into_tuple::<i32>()
                    .one(db)
                    .await?
            }
        }
        _ => None,
    };

    let current = current.zip(current_at).map(|(current, at)| {
        json!({
            "id": current.id,
            "number": at + 1,
            "text": current.text,
            "options": current.options,
            "imageUrl": current.image_url,
            "startedAt": current.start_time.as_ref().map(iso_date),
            "myAnswer": my_answer,
        })
    });
    let previous = previous.map(|previous| {
        let answer = usize::try_from(previous.correct_option_index)
            .ok()
            .and_then(|at| options_of(previous).get(at));
        json!({ "text": previous.text, "answer": answer })
    });
    let leaderboard: Vec<_> = leaders
        .into_iter()
        .map(|(user_id, name, score)| LeaderboardLine {
            user_id,
            name,
            score,
        })
        .collect();
    let state = json!({
        "event": {
            "id": event.id,
            "title": event.title,
            "description": event.description,
            "status": event.status.db_value(),
        },
        "totalQuestions": questions.len(),
        "answeredCount": completed().count(),
        "current": current,
        "previous": previous,
        "leaderboard": leaderboard,
    });
    let server = json!({ "guildName": name, "guildIcon": icon });
    Ok((NEVER_KEPT, Json(merged([server, state]))).into_response())
}
