//! `GET /events/{event_id}/stats`: who solved each challenge of a flag hunt,
//! or how the answers to a quiz question are spread.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{EventInPath, kind_of};
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_community_life::{
    event::EventType, event_ctf_challenge as challenge, event_ctf_solve as solve,
    event_participant as participant, event_quiz_question as question,
    event_quiz_question::EventStatus, event_quiz_response as response,
};
use guild_core::access::InGuild;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let kind = kind_of(db, &member, &event_id).await?;

    let stats = if kind == EventType::Ctf {
        Some(of_flag_hunt(db, &event_id).await?)
    } else {
        of_quiz(db, &event_id).await?
    };
    Ok(Json(json!({ "stats": stats })).into_response())
}

/// A participant as the statistics name them.
struct Player {
    user_id: String,
    user_tag: Option<String>,
    username: Option<String>,
}

async fn players(db: &ADb, ids: HashSet<&str>) -> Result<HashMap<String, Player>, DbErr> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let players: Vec<(String, String, Option<String>, Option<String>)> =
        participant::Entity::find()
            .select_only()
            .columns([
                participant::Column::Id,
                participant::Column::UserId,
                participant::Column::UserTag,
                participant::Column::Username,
            ])
            .filter(participant::Column::Id.is_in(ids))
            .into_tuple()
            .all(db)
            .await?;
    Ok(players
        .into_iter()
        .map(|(id, user_id, user_tag, username)| {
            let player = Player {
                user_id,
                user_tag,
                username,
            };
            (id, player)
        })
        .collect())
}

/// Each challenge with those who solved it.
async fn of_flag_hunt(db: &ADb, event_id: &str) -> Result<Value, DbErr> {
    let challenges = challenge::Entity::find()
        .filter(challenge::Column::EventId.eq(event_id))
        .order_by_asc(challenge::Column::SortOrder)
        .all(db)
        .await?;
    let solves = if challenges.is_empty() {
        Vec::new()
    } else {
        solve::Entity::find()
            .filter(solve::Column::ChallengeId.is_in(challenges.iter().map(|one| one.id.as_str())))
            .order_by_asc(solve::Column::SolvedAt)
            .all(db)
            .await?
    };
    let players = players(
        db,
        solves
            .iter()
            .map(|one| one.participant_id.as_str())
            .collect(),
    )
    .await?;

    let challenges: Vec<Value> = challenges
        .iter()
        .map(|challenge| {
            let solved: Vec<Value> = solves
                .iter()
                .filter(|solve| solve.challenge_id == challenge.id)
                .filter_map(|solve| {
                    let player = players.get(&solve.participant_id)?;
                    // The first name known, an empty one counting as none.
                    let name = [player.username.as_deref(), player.user_tag.as_deref()]
                        .into_iter()
                        .flatten()
                        .find(|name| !name.is_empty())
                        .unwrap_or(player.user_id.as_str());
                    Some(json!({
                        "userId": player.user_id,
                        "username": name,
                        "solvedAt": iso_date(&solve.solved_at),
                    }))
                })
                .collect();
            json!({
                "id": challenge.id,
                "title": challenge.title,
                "points": challenge.points,
                "xpReward": challenge.xp_reward,
                "roleIdReward": challenge.role_id_reward,
                "solveCount": solved.len(),
                "solves": solved,
            })
        })
        .collect();
    Ok(json!({ "type": "CTF", "challenges": challenges }))
}

/// The question the statistics are about: the one running, the last one over
/// while nobody answered the running one yet, else the last of the quiz.
fn shown_question(
    questions: &[question::Model],
    answers_given_to: impl Fn(&question::Model) -> usize,
) -> Option<&question::Model> {
    let is_over = |question: &&question::Model| question.status == EventStatus::Completed;
    let running = questions
        .iter()
        .find(|question| question.status == EventStatus::Ongoing);
    match running {
        Some(running) if answers_given_to(running) == 0 => {
            Some(questions.iter().rev().find(is_over).unwrap_or(running))
        }
        Some(running) => Some(running),
        None => questions.iter().find(is_over).or(questions.last()),
    }
}

/// The answers given to `question`, the first given first.
fn answers_to<'a>(
    answers: &'a [response::Model],
    question: &'a question::Model,
) -> impl Iterator<Item = &'a response::Model> {
    answers
        .iter()
        .filter(move |answer| answer.question_id == question.id)
}

/// `None` for a quiz without any question.
async fn of_quiz(db: &ADb, event_id: &str) -> Result<Option<Value>, DbErr> {
    let questions = question::Entity::find()
        .filter(question::Column::EventId.eq(event_id))
        .order_by_asc(question::Column::SortOrder)
        .order_by_asc(question::Column::Id)
        .all(db)
        .await?;
    if questions.is_empty() {
        return Ok(None);
    }
    let answers = response::Entity::find()
        .filter(response::Column::QuestionId.is_in(questions.iter().map(|one| one.id.as_str())))
        .order_by_asc(response::Column::CreatedAt)
        .all(db)
        .await?;
    let players = players(
        db,
        answers
            .iter()
            .map(|one| one.participant_id.as_str())
            .collect(),
    )
    .await?;
    let Some(shown) = shown_question(&questions, |question| {
        answers_to(&answers, question).count()
    }) else {
        return Ok(None);
    };

    // What each player last answered, in the order they first answered.
    let mut latest: Vec<(i32, Value)> = Vec::new();
    let mut place_of: HashMap<&str, usize> = HashMap::new();
    for question in &questions {
        for answer in answers_to(&answers, question) {
            let Some(player) = players.get(&answer.participant_id) else {
                continue;
            };
            let label = usize::try_from(answer.option_index)
                .ok()
                .and_then(|index| question.options.get(index))
                .and_then(Value::as_str)
                .filter(|label| !label.is_empty())
                .map_or_else(
                    || format!("Option {}", answer.option_index + 1),
                    str::to_string,
                );
            let answered = json!({
                "userId": player.user_id,
                "userTag": player.user_tag,
                "optionIndex": answer.option_index,
                "optionLabel": label,
                "isCorrect": answer.is_correct,
                "questionId": question.id,
                "questionText": question.text,
            });
            match place_of.get(player.user_id.as_str()) {
                Some(&place) if question.sort_order >= latest[place].0 => {
                    latest[place] = (question.sort_order, answered);
                }
                Some(_) => {}
                None => {
                    place_of.insert(&player.user_id, latest.len());
                    latest.push((question.sort_order, answered));
                }
            }
        }
    }

    let options = shown.options.as_array().map_or(0, Vec::len);
    let mut distribution: Map<String, Value> = (0..options)
        .map(|index| (index.to_string(), json!(0)))
        .collect();
    let mut given = Vec::new();
    for answer in answers_to(&answers, shown) {
        let chosen = distribution
            .entry(answer.option_index.to_string())
            .or_insert(json!(0));
        *chosen = json!(chosen.as_u64().unwrap_or(0) + 1);
        if let Some(player) = players.get(&answer.participant_id) {
            given.push(json!({
                "userId": player.user_id,
                "userTag": player.user_tag,
                "optionIndex": answer.option_index,
                "responseTimeMs": answer.response_time_ms,
                "isCorrect": answer.is_correct,
            }));
        }
    }
    let latest: Vec<Value> = latest.into_iter().map(|(_, answered)| answered).collect();
    Ok(Some(json!({
        "questionId": shown.id,
        "questionText": shown.text,
        "distribution": distribution,
        "options": shown.options,
        "latestResponses": latest,
        "responses": given,
    })))
}
