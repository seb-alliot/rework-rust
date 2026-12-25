//! `/fun/emoji-riddles`: the riddles the staff writes for the channel where
//! members guess what a few emojis stand for.
mod riddle_storage;

use runique::prelude::Serialize;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};
use sea_orm::TransactionTrait;

use super::{enter, note};
use crate::formulaires::EmojiRiddle;
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::web::{request::JsonBody, response::Failure},
};
use entities_community_life::fun_emoji_riddle::{ActiveModel, Column, Entity};
use form_shared::why_refused;
use guild_core::{access::InGuild, network::data_server};
use riddle_storage::{
    Written, change_under_way, check_has_room, former, of_server, read_riddle, record_saved_riddle,
    riddle_as_json, valid,
};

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

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

#[derive(Serialize)]
pub struct RiddlesAnswer<'a> {
    pub riddles: Vec<Value>,
    pub defaults: Vec<GivenRiddle<'a>>,
}

#[derive(Serialize)]
pub struct GivenRiddle<'a> {
    pub emojis: &'a str,
    pub answers: &'a [&'a str],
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
        .map(|riddle| riddle_as_json(&riddle.id, &riddle.emojis, &riddle.answers))
        .collect();
    let given: Vec<_> = GIVEN
        .iter()
        .map(|(emojis, answers)| GivenRiddle { emojis, answers })
        .collect();
    Ok(Json(RiddlesAnswer {
        riddles,
        defaults: given,
    })
    .into_response())
}

fn told(riddle: &Written) -> String {
    let Written { emojis, answers } = riddle;
    format!("Rébus {emojis} ({} réponse(s) acceptée(s)).", answers.len())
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
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    record_saved_riddle(engine, member, ADDED, &riddle).await;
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
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(why_refused(form.forms()));
    }
    change_under_way(&transaction, &data_id, former, &riddle.answers).await?;
    transaction.commit().await?;
    record_saved_riddle(engine, member, CHANGED, &riddle).await;
    Ok(())
}

#[derive(Serialize)]
pub struct AddedRiddle {
    pub riddle: Value,
}

pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let riddle = read_riddle(&body)?;
    check_has_room(&riddle.emojis, &of_server(db, &data_id).await?)?;

    let row = ActiveModel {
        guild_id: Set(data_id),
        emojis: Set(riddle.emojis.clone()),
        answers: Set(Some(riddle.answers.clone())),
        ..Default::default()
    }
    .insert(db)
    .await?;

    record_saved_riddle(&engine, &member, ADDED, &riddle).await;
    let answer = AddedRiddle {
        riddle: riddle_as_json(&row.id, &riddle.emojis, &riddle.answers),
    };
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

#[derive(Serialize)]
pub struct ChangedRiddle {
    pub riddle: Value,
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
    let riddle = read_riddle(&body)?;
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

    record_saved_riddle(&engine, &member, CHANGED, &riddle).await;
    let answer = ChangedRiddle {
        riddle: riddle_as_json(&riddle_id, &riddle.emojis, &riddle.answers),
    };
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
