//! `/staff/clearance-levels`: how far a member of the staff is trusted. For
//! information only: no right depends on it.
mod answers;

pub use answers::{LevelAnswer, LevelsAnswer, ShownLevel, UpdateLevelAnswer};
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue, TransactionTrait};

use crate::{enter, formulaires::ClearanceLevel, record_write, refused};
use base::common::{
    web::{
        request::JsonBody,
        response::{Failure, refused_by_rule},
        sent_values::{clamped, text},
    },
    writing::format::iso_date,
};
use entities_team::{
    staff_clearance_level::{ActiveModel, Column, Entity, Model},
    staff_member,
};
use form_shared::sent_columns::checked;
use guild_core::{access::InGuild, network::data_server};

#[derive(Deserialize)]
pub struct LevelInPath {
    level_id: String,
}

fn level_as_json(level: &Model) -> ShownLevel<'_> {
    ShownLevel {
        id: &level.id,
        guild_id: &level.guild_id,
        name: &level.name,
        color: level.color.as_deref(),
        rank: level.rank,
        created_at: iso_date(&level.created_at),
        updated_at: iso_date(&level.updated_at),
    }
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
    let levels: Vec<_> = levels.iter().map(level_as_json).collect();
    Ok(Json(LevelsAnswer { levels }).into_response())
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.clearance_level_not_found")
}

/// The name a level is given.
fn name_in(sent: Option<&Value>) -> Result<String, Failure> {
    let name = text(sent);
    ClearanceLevel::check_name(name)
        .map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &why))?;
    Ok(name.to_string())
}

fn color_in(sent: &Value) -> Option<String> {
    ClearanceLevel::color_in(text(Some(sent)))
}

fn rank_in(sent: &Value) -> i32 {
    clamped(Some(sent), ClearanceLevel::RANKS, 0)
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
pub(crate) async fn level_to_give(
    db: &ADb,
    data_id: &str,
    sent: &Value,
) -> Result<Option<String>, Failure> {
    let unknown = || bad_request("bot.x9_clearance_err_not_found");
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

/// `POST /staff/clearance-levels`: `{ name, color?, rank? }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let level = ActiveModel {
        name: Set(name_in(sent.get("name"))?),
        color: Set(sent.get("color").and_then(color_in)),
        rank: sent.get("rank").map_or(NotSet, |rank| Set(rank_in(rank))),
        ..Default::default()
    };
    insert(&engine, &member, level).await
}

/// The same from the form of the page.
pub async fn add_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: ClearanceLevel,
    request: &Page,
) -> Result<Response, Failure> {
    enter(&engine.db, member).await?;
    sent.with_whole_rank();
    let form = checked(sent, request).await?;
    insert(engine, member, form.changes()).await
}

/// Adds `level` to the server. Without a rank, it goes above all the others.
async fn insert(
    engine: &AEngine,
    member: &InGuild,
    mut level: ActiveModel,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    if matches!(level.rank, ActiveValue::NotSet) {
        let highest = Entity::find()
            .select_only()
            .column_as(Column::Rank.max(), "highest")
            .filter(Column::GuildId.eq(data_id.as_str()))
            .into_tuple::<Option<i32>>()
            .one(db)
            .await?
            .flatten();
        let above = highest.unwrap_or(0) + 1;
        level.rank = Set(Ord::min(*ClearanceLevel::RANKS.end(), above));
    }
    level.guild_id = Set(data_id);
    let level = level.insert(db).await.map_err(refused_by_rule)?;

    let details = format!("Niveau créé : {}", level.name);
    record_write(engine, member, "Création niveau d'habilitation", &details).await;
    let answer = Json(LevelAnswer {
        level: level_as_json(&level),
    });
    Ok((StatusCode::CREATED, answer).into_response())
}

/// `PATCH /staff/clearance-levels/{level_id}`: only what is sent changes.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(LevelInPath { level_id }): Path<LevelInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member).await?;
    let mut changes = <ActiveModel as Default>::default();
    if let Some(name) = sent.get("name") {
        changes.name = Set(name_in(Some(name))?);
    }
    if let Some(color) = sent.get("color") {
        changes.color = Set(color_in(color));
    }
    if let Some(rank) = sent.get("rank") {
        changes.rank = Set(rank_in(rank));
    }
    update(&engine, &member, &level_id, changes).await
}

/// The same from the form of the page.
pub async fn change_sent(
    engine: &AEngine,
    member: &InGuild,
    level_id: &str,
    mut sent: ClearanceLevel,
    request: &Page,
) -> Result<Response, Failure> {
    enter(&engine.db, member).await?;
    sent.with_whole_rank();
    let form = checked(sent, request).await?;
    update(engine, member, level_id, form.changes()).await
}

async fn update(
    engine: &AEngine,
    member: &InGuild,
    level_id: &str,
    mut changes: ActiveModel,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    if of_server(db, &data_id, level_id).await?.is_none() {
        return Err(not_found());
    }
    changes.id = Set(level_id.to_string());
    let level = changes.update(db).await.map_err(refused_by_rule)?;

    let details = format!("Niveau modifié : {}", level.name);
    let action = "Modification niveau d'habilitation";
    record_write(engine, member, action, &details).await;
    Ok(Json(UpdateLevelAnswer {
        level: level_as_json(&level),
    })
    .into_response())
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
    record_write(&engine, &member, action, &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
