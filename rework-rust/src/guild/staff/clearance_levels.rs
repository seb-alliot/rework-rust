//! `/staff/clearance-levels`: how far a member of the staff is trusted. For
//! information only: no right depends on it.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::TransactionTrait;

use super::{enter, refused, written};
use crate::{
    common::{
        format::iso_date,
        request::JsonBody,
        response::{Failure, refused_by_rule},
        sent_values::{clamped, cut, length, text},
    },
    entities::{
        staff_clearance_level::{ActiveModel, Column, Entity, Model},
        staff_member,
    },
    guild::{access::InGuild, network::data_server},
};

const LONGEST_NAME: usize = 50;
const LONGEST_COLOR: usize = 32;
const HIGHEST_RANK: i32 = 1000;

#[derive(Deserialize)]
pub struct LevelInPath {
    level_id: String,
}

fn shown(level: &Model) -> Value {
    json!({
        "id": level.id,
        "guildId": level.guild_id,
        "name": level.name,
        "color": level.color,
        "rank": level.rank,
        "createdAt": iso_date(&level.created_at),
        "updatedAt": iso_date(&level.updated_at),
    })
}

/// `GET /staff/clearance-levels`, from the lowest to the highest.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let levels = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::Rank)
        .order_by_asc(Column::Name)
        .all(db)
        .await?;
    let levels: Vec<Value> = levels.iter().map(shown).collect();
    Ok(Json(json!({ "levels": levels })).into_response())
}

fn wrong(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.clearance_level_not_found")
}

/// The name a level is given.
fn name_in(sent: Option<&Value>) -> Result<String, Failure> {
    let name = text(sent);
    if name.is_empty() {
        return Err(wrong("bot.x9_clearance_err_name_required"));
    }
    if length(name) > LONGEST_NAME {
        let most = LONGEST_NAME.to_string();
        let why = t("bot.x9_clearance_err_name_long").replace("{max}", &most);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    Ok(name.to_string())
}

fn color_in(sent: &Value) -> Option<String> {
    let color = cut(text(Some(sent)), LONGEST_COLOR);
    (!color.is_empty()).then(|| color.to_string())
}

fn rank_in(sent: &Value) -> i32 {
    clamped(Some(sent), 0..=HIGHEST_RANK, 0)
}

/// The level `id` of the server.
async fn of_server(db: &ADb, data_id: &str, id: &str) -> Result<Option<Model>, DbErr> {
    Entity::find_by_id(id)
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await
}

/// The level to give a grade: none for `null` or an empty text, else one of
/// the server. An unknown one is refused rather than lost without a word.
pub(super) async fn to_give(
    db: &ADb,
    data_id: &str,
    sent: &Value,
) -> Result<Option<String>, Failure> {
    let unknown = || wrong("bot.x9_clearance_err_not_found");
    match sent {
        Value::Null => Ok(None),
        Value::String(id) if id.is_empty() => Ok(None),
        Value::String(id) => {
            let level = of_server(db, data_id, id).await?.ok_or_else(unknown)?;
            Ok(Some(level.id))
        }
        _ => Err(unknown()),
    }
}

/// `POST /staff/clearance-levels`: `{ name, color?, rank? }`. Without a rank,
/// the level goes above all the others.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let name = name_in(sent.get("name"))?;
    let rank = match sent.get("rank") {
        Some(rank) => rank_in(rank),
        None => {
            let highest = Entity::find()
                .select_only()
                .column_as(Column::Rank.max(), "highest")
                .filter(Column::GuildId.eq(data_id.as_str()))
                .into_tuple::<Option<i32>>()
                .one(db)
                .await?
                .flatten();
            Ord::min(HIGHEST_RANK, highest.unwrap_or(0) + 1)
        }
    };
    let level = ActiveModel {
        guild_id: Set(data_id),
        name: Set(name),
        color: Set(sent.get("color").and_then(color_in)),
        rank: Set(rank),
        ..Default::default()
    }
    .insert(db)
    .await
    .map_err(refused_by_rule)?;

    let details = format!("Niveau créé : {}", level.name);
    written(&engine, &member, "Création niveau d'habilitation", &details).await;
    let answer = Json(json!({ "level": shown(&level) }));
    Ok((StatusCode::CREATED, answer).into_response())
}

/// `PATCH /staff/clearance-levels/{level_id}`: only what is sent changes.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(LevelInPath { level_id }): Path<LevelInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let mut changes = ActiveModel {
        id: Set(level_id.clone()),
        ..Default::default()
    };
    if let Some(name) = sent.get("name") {
        changes.name = Set(name_in(Some(name))?);
    }
    if let Some(color) = sent.get("color") {
        changes.color = Set(color_in(color));
    }
    if let Some(rank) = sent.get("rank") {
        changes.rank = Set(rank_in(rank));
    }
    if of_server(db, &data_id, &level_id).await?.is_none() {
        return Err(not_found());
    }
    let level = changes.update(db).await.map_err(refused_by_rule)?;

    let details = format!("Niveau modifié : {}", level.name);
    let action = "Modification niveau d'habilitation";
    written(&engine, &member, action, &details).await;
    Ok(Json(json!({ "level": shown(&level) })).into_response())
}

/// `DELETE /staff/clearance-levels/{level_id}`. The database takes it back from
/// the grades and from the members who had it as their general one; those of
/// the poles, kept in JSON, are taken back here.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(LevelInPath { level_id }): Path<LevelInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let Some(level) = of_server(db, &data_id, &level_id).await? else {
        return Err(not_found());
    };

    let transaction = db.begin().await?;
    // Locked: a clearance given meanwhile would be written over.
    let members: Vec<(String, Value)> = staff_member::Entity::find()
        .select_only()
        .columns([
            staff_member::Column::Id,
            staff_member::Column::PoleClearances,
        ])
        .filter(staff_member::Column::GuildId.eq(data_id))
        .lock_exclusive()
        .into_tuple()
        .all(&transaction)
        .await?;
    for (id, mut poles) in members {
        let Some(given) = poles.as_object_mut() else {
            continue;
        };
        let before = given.len();
        given.retain(|_, level| level.as_str() != Some(level_id.as_str()));
        if given.len() < before {
            let without = staff_member::ActiveModel {
                id: Set(id),
                pole_clearances: Set(poles),
                ..Default::default()
            };
            without.update(&transaction).await?;
        }
    }
    Entity::delete_by_id(level_id.as_str())
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    let details = format!("Niveau supprimé : {}", level.name);
    let action = "Suppression niveau d'habilitation";
    written(&engine, &member, action, &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
