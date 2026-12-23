//! `/fun/emoji-riddles`: the riddles the staff writes for the channel where
//! members guess what a few emojis stand for.
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::TransactionTrait;

use super::enter;
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        format::without_accents,
        request::JsonBody,
        response::Failure,
        sent_values::{length, text},
    },
    entities::{
        fun_emoji_riddle::{ActiveModel, Column, Entity},
        fun_game_state as games,
    },
    guild::{access::InGuild, journal, network::data_server},
};

const MOST_RIDDLES: usize = 200;
const MOST_ANSWERS: usize = 10;
/// Of the emojis, and of each answer.
const LONGEST: usize = 100;

/// The riddles the bot brings, drawn with those of the staff.
const GIVEN: [(&str, &[&str]); 12] = [
    ("🦁👑", &["le roi lion", "roi lion"]),
    ("🕷️👨", &["spider-man", "spiderman"]),
    (
        "🧊👸❄️",
        &["la reine des neiges", "reine des neiges", "frozen"],
    ),
    ("🦇👨", &["batman"]),
    ("🍫🏭", &["charlie et la chocolaterie"]),
    ("👽📞🏠", &["et", "e.t."]),
    ("🧙‍♂️💍", &["le seigneur des anneaux", "seigneur des anneaux"]),
    ("🐉🎂", &["shrek"]),
    ("🚢🧊💔", &["titanic"]),
    ("👨‍🚀🌾🥔", &["seul sur mars"]),
    ("🐟🔍", &["le monde de nemo", "nemo"]),
    ("🦖🏝️", &["jurassic park"]),
];

#[derive(Deserialize)]
pub struct RiddleInPath {
    riddle_id: String,
}

struct Riddle {
    id: String,
    emojis: String,
    answers: Vec<String>,
}

/// What the staff wrote: the emojis, and the answers they accept.
struct Written {
    emojis: String,
    answers: Vec<String>,
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// The riddles of the server, the oldest first.
async fn of_server(db: &ADb, data_id: &str) -> Result<Vec<Riddle>, DbErr> {
    let riddles: Vec<(String, String, Option<Vec<String>>)> = Entity::find()
        .select_only()
        .columns([Column::Id, Column::Emojis, Column::Answers])
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await?;
    Ok(riddles
        .into_iter()
        .map(|(id, emojis, answers)| Riddle {
            id,
            emojis,
            answers: answers.unwrap_or_default(),
        })
        .collect())
}

fn shown(id: &str, emojis: &str, answers: &[String]) -> Value {
    json!({ "id": id, "emojis": emojis, "answers": answers })
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let riddles = of_server(db, &data_id).await?;

    let riddles: Vec<Value> = riddles
        .iter()
        .map(|riddle| shown(&riddle.id, &riddle.emojis, &riddle.answers))
        .collect();
    let given: Vec<Value> = GIVEN
        .iter()
        .map(|(emojis, answers)| json!({ "emojis": emojis, "answers": answers }))
        .collect();
    Ok(Json(json!({ "riddles": riddles, "defaults": given })).into_response())
}

/// An answer as the bot compares it: without accents, case nor punctuation,
/// in any writing.
fn compared(answer: &str) -> String {
    let kept: String = without_accents(answer)
        .chars()
        .filter(|letter| letter.is_alphanumeric() || *letter == ' ')
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn written(body: &Value) -> Result<Written, Failure> {
    let bad = |why: &str| refused(StatusCode::BAD_REQUEST, why);
    let emojis = text(body.get("emojis"));
    if emojis.is_empty() {
        return Err(bad("api.riddle_needs_emojis"));
    }
    if length(emojis) > LONGEST {
        return Err(bad("api.riddle_too_long"));
    }
    let Some(sent) = body.get("answers").and_then(Value::as_array) else {
        return Err(bad("api.riddle_needs_answer"));
    };
    let mut known = HashSet::new();
    let mut answers = Vec::new();
    for answer in sent.iter().filter_map(Value::as_str).map(str::trim) {
        // Punctuation alone could never be guessed.
        let key = compared(answer);
        if key.is_empty() || known.contains(&key) {
            continue;
        }
        if length(answer) > LONGEST {
            return Err(bad("api.riddle_answer_too_long"));
        }
        known.insert(key);
        answers.push(answer.to_string());
    }
    if answers.is_empty() {
        return Err(bad("api.riddle_needs_answer"));
    }
    if answers.len() > MOST_ANSWERS {
        let why = tf("api.riddle_too_many_answers", &[&MOST_ANSWERS.to_string()]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    Ok(Written {
        emojis: emojis.to_string(),
        answers,
    })
}

/// The bot tells the riddle under way by its emojis: two can't have the same.
fn check_is_new(emojis: &str, others: &[Riddle], id: Option<&str>) -> Result<(), Failure> {
    let is_taken = others
        .iter()
        .any(|other| other.emojis == emojis && Some(other.id.as_str()) != id);
    if is_taken {
        Err(refused(StatusCode::CONFLICT, "api.riddle_exists"))
    } else {
        Ok(())
    }
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Fun",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

fn told(riddle: &Written) -> String {
    let Written { emojis, answers } = riddle;
    format!("Rébus {emojis} ({} réponse(s) acceptée(s)).", answers.len())
}

pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let riddle = written(&body)?;
    let others = of_server(db, &data_id).await?;
    check_is_new(&riddle.emojis, &others, None)?;
    if others.len() >= MOST_RIDDLES {
        let why = tf("api.riddle_too_many", &[&MOST_RIDDLES.to_string()]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let saved = ActiveModel {
        guild_id: Set(data_id),
        emojis: Set(riddle.emojis.clone()),
        answers: Set(Some(riddle.answers.clone())),
        ..Default::default()
    }
    .insert(db)
    .await?;

    note(db, &member, "Ajout Rébus Emoji", &told(&riddle)).await;
    let answer = json!({ "riddle": shown(&saved.id, &riddle.emojis, &riddle.answers) });
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(RiddleInPath { riddle_id }): Path<RiddleInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let riddle = written(&body)?;
    let riddles = of_server(db, &data_id).await?;
    let Some(former) = riddles.iter().find(|known| known.id == riddle_id) else {
        return Err(refused(StatusCode::NOT_FOUND, "api.riddle_not_found"));
    };
    check_is_new(&riddle.emojis, &riddles, Some(&riddle_id))?;

    let former_answers = serde_json::to_string(&former.answers)?;
    let answers = serde_json::to_string(&riddle.answers)?;
    let transaction = db.begin().await?;
    ActiveModel {
        id: Set(riddle_id.clone()),
        emojis: Set(riddle.emojis.clone()),
        answers: Set(Some(riddle.answers.clone())),
        ..Default::default()
    }
    .update(&transaction)
    .await?;
    // The riddle under way takes the new answers at once, not its emojis: the
    // channel already shows the former ones. A given riddle may have the same
    // emojis, hence the answers in the filter.
    games::Entity::update_many()
        .col_expr(games::Column::EmojiRiddleAnswer, Expr::value(answers))
        .filter(games::Column::GuildId.eq(data_id))
        .filter(games::Column::EmojiRiddleEmojis.eq(former.emojis.as_str()))
        .filter(games::Column::EmojiRiddleAnswer.eq(former_answers))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    note(db, &member, "Modification Rébus Emoji", &told(&riddle)).await;
    let answer = json!({ "riddle": shown(&riddle_id, &riddle.emojis, &riddle.answers) });
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(answer).into_response())
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(RiddleInPath { riddle_id }): Path<RiddleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(riddle_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(refused(StatusCode::NOT_FOUND, "api.riddle_not_found"));
    }

    let details = "Un rébus emoji a été supprimé depuis le dashboard.";
    note(db, &member, "Suppression Rébus Emoji", details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
