//! `/fun/emoji-riddles`: the riddles the staff writes for the channel where
//! members guess what a few emojis stand for.
use runique::prelude::serde_json::{Value, json};
use runique::{
    http::request::Request as Page,
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use super::{enter, note};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{request::JsonBody, response::Failure, sent_values::text},
    entities::{
        fun_emoji_riddle::{ActiveModel, Column, Entity},
        fun_game_state as games,
    },
    formulaires::{fun::EmojiRiddle, shared::why_refused},
    guild::{access::InGuild, network::data_server},
};

const MOST_RIDDLES: usize = 200;
/// What the journal calls each deed.
const ADDED: &str = "Ajout Rébus Emoji";
const CHANGED: &str = "Modification Rébus Emoji";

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

fn written(body: &Value) -> Result<Written, Failure> {
    let bad = |why: String| Failure::refused(StatusCode::BAD_REQUEST, &why);
    let emojis = text(body.get("emojis"));
    EmojiRiddle::check_emojis(emojis).map_err(bad)?;
    let sent = body.get("answers").and_then(Value::as_array);
    let sent = sent.into_iter().flatten().filter_map(Value::as_str);
    Ok(Written {
        emojis: emojis.to_string(),
        answers: EmojiRiddle::accepted(sent).map_err(bad)?,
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

fn told(riddle: &Written) -> String {
    let Written { emojis, answers } = riddle;
    format!("Rébus {emojis} ({} réponse(s) acceptée(s)).", answers.len())
}

/// Refuses a riddle more than the server can have, or one it has.
fn check_has_room(emojis: &str, others: &[Riddle]) -> Result<(), Failure> {
    check_is_new(emojis, others, None)?;
    if others.len() < MOST_RIDDLES {
        return Ok(());
    }
    let why = tf("api.riddle_too_many", &[&MOST_RIDDLES.to_string()]);
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

/// The riddle `id` among `riddles`, which may take the emojis `emojis`.
fn former<'a>(riddles: &'a [Riddle], id: &str, emojis: &str) -> Result<&'a Riddle, Failure> {
    let former = riddles.iter().find(|known| known.id == id);
    let former = former.ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.riddle_not_found"))?;
    check_is_new(emojis, riddles, Some(id))?;
    Ok(former)
}

/// Gives the riddle under way its new answers at once, not its emojis: the channel
/// already shows the former ones. A given riddle may have the same emojis, hence the
/// answers in the filter.
async fn change_under_way(
    transaction: &DatabaseTransaction,
    data_id: &str,
    former: &Riddle,
    answers: &[String],
) -> Result<(), Failure> {
    let former_answers = serde_json::to_string(&former.answers)?;
    let answers = serde_json::to_string(answers)?;
    games::Entity::update_many()
        .col_expr(games::Column::EmojiRiddleAnswer, Expr::value(answers))
        .filter(games::Column::GuildId.eq(data_id))
        .filter(games::Column::EmojiRiddleEmojis.eq(former.emojis.as_str()))
        .filter(games::Column::EmojiRiddleAnswer.eq(former_answers))
        .exec(transaction)
        .await?;
    Ok(())
}

/// Tells the journal that `riddle` is saved, and the bot to read it again.
async fn saved(engine: &AEngine, member: &InGuild, action: &str, riddle: &Written) {
    note(&engine.db, member, action, &told(riddle)).await;
    forget_server_at_once(engine, &member.guild_id).await;
}

impl Written {
    fn of(form: &EmojiRiddle) -> Self {
        Self {
            emojis: form.emojis(),
            answers: form.answers(),
        }
    }
}

/// Adds the riddle `sent` from the page.
pub async fn add_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: EmojiRiddle,
    request: &Page,
) -> Result<(), Failure> {
    let db = &engine.db;
    enter(db, member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    // Not a field: the member can't send it.
    sent.add_value("guild_id", &data_id);
    let form = valid(sent, request).await?;
    let riddle = Written::of(&form);
    check_has_room(&riddle.emojis, &of_server(db, &data_id).await?)?;
    if let Err(form) = form.save(db).await {
        return Err(why_refused(form.forms()));
    }
    saved(engine, member, ADDED, &riddle).await;
    Ok(())
}

/// Changes the riddle `id` as `sent` from the page, whose address names it.
pub async fn change_sent(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    sent: EmojiRiddle,
    request: &Page,
) -> Result<(), Failure> {
    let db = &engine.db;
    enter(db, member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let form = valid(sent, request).await?;
    let riddle = Written::of(&form);
    let riddles = of_server(db, &data_id).await?;
    let former = former(&riddles, id, &riddle.emojis)?;

    let transaction = db.begin().await?;
    if let Err(form) = form.save(&transaction).await {
        return Err(why_refused(form.forms()));
    }
    change_under_way(&transaction, &data_id, former, &riddle.answers).await?;
    transaction.commit().await?;
    saved(engine, member, CHANGED, &riddle).await;
    Ok(())
}

async fn valid(sent: EmojiRiddle, request: &Page) -> Result<ValidationForm<EmojiRiddle>, Failure> {
    let form = ValidationForm::try_form(sent, request).await;
    form.map_err(|form| why_refused(form.forms()))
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
    check_has_room(&riddle.emojis, &of_server(db, &data_id).await?)?;

    let row = ActiveModel {
        guild_id: Set(data_id),
        emojis: Set(riddle.emojis.clone()),
        answers: Set(Some(riddle.answers.clone())),
        ..Default::default()
    }
    .insert(db)
    .await?;

    saved(&engine, &member, ADDED, &riddle).await;
    let answer = json!({ "riddle": shown(&row.id, &riddle.emojis, &riddle.answers) });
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
    let former = former(&riddles, &riddle_id, &riddle.emojis)?;

    let transaction = db.begin().await?;
    ActiveModel {
        id: Set(riddle_id.clone()),
        emojis: Set(riddle.emojis.clone()),
        answers: Set(Some(riddle.answers.clone())),
        ..Default::default()
    }
    .update(&transaction)
    .await?;
    change_under_way(&transaction, &data_id, former, &riddle.answers).await?;
    transaction.commit().await?;

    saved(&engine, &member, CHANGED, &riddle).await;
    let answer = json!({ "riddle": shown(&riddle_id, &riddle.emojis, &riddle.answers) });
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
