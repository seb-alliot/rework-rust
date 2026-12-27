//! How the answers to a question of a quiz are spread.
use std::collections::BTreeMap;

use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};
use sea_orm::{DerivePartialModel, JoinType, QueryTrait, RelationDef};

use entities_community_life::{
    event_participant as participant, event_quiz_question as question,
    event_quiz_question::EventStatus, event_quiz_response as response,
};

/// A question, as the statistics need it.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "question::Entity")]
struct Question {
    id: String,
    text: String,
    options: Value,
    sort_order: i32,
    status: EventStatus,
}

/// An answer to a question.
struct Answer {
    option_index: i32,
    is_correct: bool,
    response_time_ms: Option<i32>,
    /// The identifier and the tag of who gave it.
    player: Option<(String, Option<String>)>,
}

/// The answers to each question of a quiz, the first given first.
async fn answers_of(db: &ADb, event_id: &str) -> Result<HashMap<String, Vec<Answer>>, DbErr> {
    type Row = (
        String,
        i32,
        bool,
        Option<i32>,
        Option<String>,
        Option<String>,
    );
    let questions = question::Entity::find()
        .select_only()
        .column(question::Column::Id)
        .filter(question::Column::EventId.eq(event_id))
        .into_query();
    let by: RelationDef = response::Entity::belongs_to(participant::Entity)
        .from(response::Column::ParticipantId)
        .to(participant::Column::Id)
        .into();
    let rows: Vec<Row> = response::Entity::find()
        .select_only()
        .columns([
            response::Column::QuestionId,
            response::Column::OptionIndex,
            response::Column::IsCorrect,
            response::Column::ResponseTimeMs,
        ])
        .columns([participant::Column::UserId, participant::Column::UserTag])
        .join(JoinType::LeftJoin, by)
        .filter(response::Column::QuestionId.in_subquery(questions))
        .order_by_asc(response::Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await?;
    let mut answers: HashMap<String, Vec<Answer>> = HashMap::new();
    for (question_id, option_index, is_correct, response_time_ms, user_id, tag) in rows {
        answers.entry(question_id).or_default().push(Answer {
            option_index,
            is_correct,
            response_time_ms,
            player: user_id.map(|user_id| (user_id, tag)),
        });
    }
    Ok(answers)
}

/// The question the statistics are about: the one running, the last one over
/// while nobody answered the running one yet, else the last of the quiz.
fn shown_question(
    questions: &[Question],
    answers_given_to: impl Fn(&Question) -> usize,
) -> Option<&Question> {
    let is_over = |question: &&Question| question.status == EventStatus::Completed;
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Quiz {
    question_id: String,
    question_text: String,
    /// How many chose each option, by its place.
    distribution: BTreeMap<String, u64>,
    options: Value,
    latest_responses: Vec<LatestResponse>,
    responses: Vec<GivenAnswer>,
}

/// What a player answered last.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LatestResponse {
    user_id: String,
    user_tag: Option<String>,
    option_index: i32,
    option_label: String,
    is_correct: bool,
    question_id: String,
    question_text: String,
}

/// An answer to the question shown.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GivenAnswer {
    user_id: String,
    user_tag: Option<String>,
    option_index: i32,
    response_time_ms: Option<i32>,
    is_correct: bool,
}

/// The text of the chosen option.
fn option_label(question: &Question, chosen: i32) -> String {
    usize::try_from(chosen)
        .ok()
        .and_then(|index| question.options.get(index))
        .and_then(Value::as_str)
        .filter(|label| !label.is_empty())
        .map_or_else(|| format!("Option {}", chosen + 1), str::to_string)
}

/// What each player last answered, in the order they first answered.
fn latest_responses<'a>(
    questions: &'a [Question],
    answers_to: impl Fn(&Question) -> &'a [Answer],
) -> Vec<LatestResponse> {
    let mut latest: Vec<(&Question, &Answer)> = Vec::new();
    let mut place_of: HashMap<&str, usize> = HashMap::new();
    for question in questions {
        for answer in answers_to(question) {
            let Some((user_id, _)) = &answer.player else {
                continue;
            };
            match place_of.get(user_id.as_str()) {
                Some(&place) if question.sort_order >= latest[place].0.sort_order => {
                    latest[place] = (question, answer);
                }
                Some(_) => {}
                None => {
                    place_of.insert(user_id, latest.len());
                    latest.push((question, answer));
                }
            }
        }
    }
    latest
        .into_iter()
        .filter_map(|(question, answer)| {
            let (user_id, user_tag) = answer.player.clone()?;
            Some(LatestResponse {
                user_id,
                user_tag,
                option_index: answer.option_index,
                option_label: option_label(question, answer.option_index),
                is_correct: answer.is_correct,
                question_id: question.id.clone(),
                question_text: question.text.clone(),
            })
        })
        .collect()
}

/// `None` for a quiz without any question.
pub(super) async fn of_quiz(db: &ADb, event_id: &str) -> Result<Option<Quiz>, DbErr> {
    let questions = question::Entity::find()
        .filter(question::Column::EventId.eq(event_id))
        .order_by_asc(question::Column::SortOrder)
        .order_by_asc(question::Column::Id)
        .into_partial_model::<Question>()
        .all(db);
    let (questions, answers) = tokio::try_join!(questions, answers_of(db, event_id))?;
    let answers_to = |question: &Question| answers.get(&question.id).map_or(&[][..], Vec::as_slice);
    let Some(shown) = shown_question(&questions, |question| answers_to(question).len()) else {
        return Ok(None);
    };

    let options = shown.options.as_array().map_or(0, Vec::len);
    let mut distribution: BTreeMap<String, u64> =
        (0..options).map(|index| (index.to_string(), 0)).collect();
    for answer in answers_to(shown) {
        *distribution
            .entry(answer.option_index.to_string())
            .or_default() += 1;
    }
    let responses = answers_to(shown)
        .iter()
        .filter_map(|answer| {
            let (user_id, user_tag) = answer.player.clone()?;
            Some(GivenAnswer {
                user_id,
                user_tag,
                option_index: answer.option_index,
                response_time_ms: answer.response_time_ms,
                is_correct: answer.is_correct,
            })
        })
        .collect();
    Ok(Some(Quiz {
        question_id: shown.id.clone(),
        question_text: shown.text.clone(),
        distribution,
        options: shown.options.clone(),
        latest_responses: latest_responses(&questions, answers_to),
        responses,
    }))
}
